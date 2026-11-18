use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;

use anyhow::{Context, Result, bail};
use kiln_bake::{LayerZoomRule, RuleSet, Scratch, UnitInspect, clip_rect, inspect_unit};
use kiln_core::{
    DatasetId, FeatureRef, Frame, GeomKind, GersId, GridRect, GridXY, KeepZoom, Node, Resources,
    WorldRect, ZoomRange, world_per_px,
};
use kiln_geom::{
    Chain, Lines, PiecesInRegion, RingGroups, Rings, clip_close, clip_lines, snap, snap_xy,
};
use kiln_ingest::{IngestOptions, WholeFeature, whole_features};
use kiln_settings::{Layer, Profile};
use kiln_store::{Extent, Store};

use crate::{ExactArgs, Findings, tile_name};

const WORLD: i64 = 1 << 32;

// One feature of a unit in canonical form: polygons (rings), lines, or one point, all in tile units.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Shape {
    Polygons(Vec<Vec<Vec<GridXY>>>),
    Lines(Vec<Vec<GridXY>>),
    Point(GridXY),
}

type Unit = Vec<(GersId, Shape)>;

// C1: every unit's geometry from the store against the same clip of the whole feature (PLAN 5).
pub(crate) fn run(args: &ExactArgs) -> Result<()> {
    let store = Store::open(&args.store)?;
    let profile = Profile::load(args.profile.as_deref())?;
    let rules = RuleSet::build(&profile, store.manifest())?;
    let zooms = args.zooms.unwrap_or(ZoomRange {
        min: 0,
        max: profile.max_zoom,
    });
    for name in &args.layers {
        if !profile.layers.iter().any(|l| &l.name == name) {
            bail!("no layer {name:?} in the profile");
        }
    }
    let scratch_dir = args.store.join(".check-exact");
    let opts = IngestOptions {
        source: args.source.clone(),
        store: args.store.clone(),
        bbox: match store.manifest().extent {
            Extent::Bbox(b) => Some(b),
            Extent::Planet => None,
        },
        settings: args.settings.clone(),
        from_pass: None,
        resources: Resources {
            work_dir: Some(scratch_dir.clone()),
            ..Resources::default()
        },
    };
    let mut findings = Findings::default();
    let mut scratch = Scratch::default();
    let mut units = 0u64;
    let result = (|| -> Result<()> {
        for (index, layer) in profile.layers.iter().enumerate() {
            if !args.layers.is_empty() && !args.layers.contains(&layer.name) {
                continue;
            }
            let features = layer_features(&store, &opts, layer)?;
            for z in zooms.min..=zooms.max {
                let Some(rule) = rules.rule(index, z) else {
                    continue;
                };
                let ctx = Ctx {
                    store: &store,
                    rule,
                    layer,
                    extent: profile.extent,
                };
                units += ctx.zoom(z, &features, &mut scratch, &mut findings);
            }
        }
        Ok(())
    })();
    let _ = fs::remove_dir_all(&scratch_dir);
    result?;
    println!("exact: compared {units} units");
    findings.finish("exact")
}

// A whole feature of the layer with its store row.
struct Whole {
    ds: DatasetId,
    row: FeatureRef,
    feature: WholeFeature,
}

fn layer_features(store: &Store, opts: &IngestOptions, layer: &Layer) -> Result<Vec<Whole>> {
    let mut out = Vec::new();
    for &ds in &layer.datasets {
        let Some(d) = store.manifest().datasets.get(&ds) else {
            bail!("layer {}: dataset {ds} is not in the store", layer.name);
        };
        let rows: HashMap<GersId, FeatureRef> = (0..d.features)
            .map(|f| (store.feature(ds, FeatureRef(f)).id(), FeatureRef(f)))
            .collect();
        let mut seen = HashSet::new();
        let wholes = whole_features(opts, ds).with_context(|| format!("whole features of {ds}"))?;
        for feature in wholes {
            let feature = feature?;
            // Copies of one id are identical; the store keeps one.
            if !seen.insert((feature.id, feature.source_part)) {
                continue;
            }
            let Some(&row) = rows.get(&feature.id) else {
                bail!(
                    "{ds}: {} is a whole feature but has no store row",
                    feature.id
                );
            };
            out.push(Whole { ds, row, feature });
        }
    }
    Ok(out)
}

struct Ctx<'a> {
    store: &'a Store,
    rule: &'a LayerZoomRule,
    layer: &'a Layer,
    extent: u32,
}

impl Ctx<'_> {
    // Every tile at z whose square may hold a selected feature; returns the units compared.
    fn zoom(
        &self,
        z: u8,
        features: &[Whole],
        scratch: &mut Scratch,
        findings: &mut Findings,
    ) -> u64 {
        let selected: Vec<&Whole> = features
            .iter()
            .filter(|w| self.rule.selects(w.ds, &self.store.feature(w.ds, w.row)))
            .collect();
        let mut tiles: BTreeMap<u64, Vec<usize>> = BTreeMap::new();
        for (i, w) in selected.iter().enumerate() {
            for tile in self.tiles(z, &w.feature) {
                tiles.entry(tile.hilbert()).or_default().push(i);
            }
        }
        let (part_t, vertex_t) = (self.rule.part_threshold(), self.rule.vertex_threshold());
        let mut inspect = UnitInspect {
            kind: GeomKind::Point,
            ids: Vec::new(),
            rings: Rings::default(),
            lines: Lines::default(),
            points: Vec::new(),
            groups: RingGroups::default(),
        };
        for (&h, members) in &tiles {
            let tile = Node::from_hilbert(z, h);
            let reference = self.reference(
                tile,
                members.iter().map(|&i| selected[i]),
                (part_t, vertex_t),
            );
            inspect.ids.clear();
            inspect.rings.clear();
            inspect.lines.clear();
            inspect.points.clear();
            inspect.groups.clear();
            inspect_unit(self.store, self.rule, tile, scratch, &mut inspect);
            let unit = canonical_inspect(&inspect);
            if unit != reference {
                findings.add(format_args!(
                    "{} layer {}: {}",
                    tile_name(tile),
                    self.layer.name,
                    first_difference(&reference, &unit)
                ));
            }
        }
        tiles.len() as u64
    }

    // Tiles whose clip square meets the feature's bounding box, x wrapped around the world.
    fn tiles(&self, z: u8, f: &WholeFeature) -> Vec<Node> {
        let points = f.parts.iter().flat_map(|p| &p.xy);
        let (mut x0, mut y0, mut x1, mut y1) = (i64::MAX, i64::MAX, i64::MIN, i64::MIN);
        for p in points {
            let (x, y) = (p.x as i64, i64::from(p.y));
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
        if x0 > x1 {
            return Vec::new();
        }
        let n = 1i64 << z;
        let size = WORLD >> z;
        let buffer = (self.layer.buffer_px * world_per_px(z)).ceil() as i64 + 1;
        let tx0 = (x0 - buffer).div_euclid(size);
        let tx1 = (x1 + buffer).div_euclid(size).min(tx0 + n - 1);
        let ty0 = (y0 - buffer).div_euclid(size).max(0);
        let ty1 = (y1 + buffer).div_euclid(size).min(n - 1);
        let mut out = Vec::new();
        for ty in ty0..=ty1 {
            for tx in tx0..=tx1 {
                out.push(Node {
                    z,
                    x: tx.rem_euclid(n) as u32,
                    y: ty as u32,
                });
            }
        }
        out
    }

    // The unit from whole features: keep filters, the clip square per world copy, close, snap.
    fn reference<'w>(
        &self,
        tile: Node,
        members: impl Iterator<Item = &'w Whole>,
        (part_t, vertex_t): (KeepZoom, KeepZoom),
    ) -> Unit {
        let origin = tile.rect();
        let frame = Frame {
            x: origin.min_x,
            y: origin.min_y,
        };
        let clip = clip_rect(self.rule, tile);
        let square = frame.rect(clip);
        let copies = world_copies(clip);
        let mut unit = Unit::new();
        for w in members {
            let f = &w.feature;
            let present = |p: usize| {
                let part = &f.parts[p];
                let outer = &f.parts[part.polygon as usize];
                [part, outer]
                    .iter()
                    .all(|q| q.keep.unwrap_or(KeepZoom::NEVER).present(part_t))
            };
            let kept = |p: usize, k: i64| -> Vec<GridXY> {
                let part = &f.parts[p];
                let at = frame.world_copy(k);
                part.xy
                    .iter()
                    .zip(&part.vertex_keep)
                    .filter(|(_, keep)| keep.present(vertex_t))
                    .map(|(&v, _)| at.to_grid(v))
                    .collect()
            };
            match w.ds.kind {
                GeomKind::Polygon => {
                    let mut input = PiecesInRegion::default();
                    for k in copies.clone() {
                        for p in (0..f.parts.len()).filter(|&p| present(p)) {
                            let start = input.xy.len() as u32;
                            input.xy.extend(kept(p, k));
                            input.chains.push(Chain {
                                xy: start..input.xy.len() as u32,
                                closed: true,
                            });
                        }
                    }
                    // Whole rings are complete everywhere: they are their own stored geometry.
                    input.stored = input.chains.clone();
                    input.complete = input.xy.iter().fold(square, |r, p| GridRect {
                        min_x: r.min_x.min(p.x - 1),
                        min_y: r.min_y.min(p.y - 1),
                        max_x: r.max_x.max(p.x + 1),
                        max_y: r.max_y.max(p.y + 1),
                    });
                    let mut rings = Rings::default();
                    clip_close(&input, square, &mut rings);
                    snap(&mut rings, tile, frame, self.extent);
                    if let Some(shape) = polygons(&rings, 0) {
                        unit.push((f.id, shape));
                    }
                }
                GeomKind::Line => {
                    let mut lines = Lines::default();
                    for k in copies.clone() {
                        for p in (0..f.parts.len()).filter(|&p| present(p)) {
                            clip_lines(&kept(p, k), square, &mut lines);
                        }
                    }
                    snap_xy(&mut lines.xy, tile, frame, self.extent);
                    let shape: Vec<Vec<GridXY>> = lines
                        .lines
                        .iter()
                        .map(|r| lines.xy[r.start as usize..r.end as usize].to_vec())
                        .collect();
                    if !shape.is_empty() {
                        unit.push((f.id, canonical_lines(shape)));
                    }
                }
                GeomKind::Point => {
                    for k in copies.clone() {
                        for p in (0..f.parts.len()).filter(|&p| present(p)) {
                            for mut v in kept(p, k) {
                                if inside(square, v) {
                                    snap_xy(std::slice::from_mut(&mut v), tile, frame, self.extent);
                                    unit.push((f.id, Shape::Point(v)));
                                }
                            }
                        }
                    }
                }
            }
        }
        unit.sort();
        unit
    }
}

// World copies k whose positions [k * 2^32, (k + 1) * 2^32] (east edge included) meet the half-open rect.
fn world_copies(r: WorldRect) -> std::ops::RangeInclusive<i64> {
    (r.min_x - 1).div_euclid(WORLD)..=(r.max_x - 1).div_euclid(WORLD)
}

// Half-open, as every rectangle (PLAN 2.1).
fn inside(r: GridRect, p: GridXY) -> bool {
    r.min_x <= p.x && p.x < r.max_x && r.min_y <= p.y && p.y < r.max_y
}

fn canonical_inspect(inspect: &UnitInspect) -> Unit {
    let mut unit = Unit::new();
    match inspect.kind {
        GeomKind::Polygon => {
            for (f, &id) in inspect.ids.iter().enumerate() {
                if let Some(shape) = polygons(&inspect.rings, f) {
                    unit.push((id, shape));
                }
            }
        }
        GeomKind::Line => {
            for (f, &id) in inspect.ids.iter().enumerate() {
                let Some(range) = inspect.lines.features.get(f) else {
                    continue;
                };
                let shape: Vec<Vec<GridXY>> = inspect.lines.lines
                    [range.start as usize..range.end as usize]
                    .iter()
                    .map(|r| inspect.lines.xy[r.start as usize..r.end as usize].to_vec())
                    .collect();
                if !shape.is_empty() {
                    unit.push((id, canonical_lines(shape)));
                }
            }
        }
        GeomKind::Point => {
            for (&id, &p) in inspect.ids.iter().zip(&inspect.points) {
                unit.push((id, Shape::Point(p)));
            }
        }
    }
    unit.sort();
    unit
}

// Feature `f` of `rings`, each ring rotated to its smallest vertex, polygons sorted; None when empty.
fn polygons(rings: &Rings, f: usize) -> Option<Shape> {
    let range = rings.features.get(f)?;
    let mut out: Vec<Vec<Vec<GridXY>>> = Vec::new();
    for p in range.clone() {
        let polygon = &rings.polygons[p as usize];
        let mut ring_list: Vec<Vec<GridXY>> = rings.rings
            [polygon.start as usize..polygon.end as usize]
            .iter()
            .map(|r| rotated(&rings.xy[r.start as usize..r.end as usize]))
            .collect();
        if ring_list.is_empty() {
            continue;
        }
        ring_list[1..].sort();
        out.push(ring_list);
    }
    out.sort();
    (!out.is_empty()).then_some(Shape::Polygons(out))
}

fn rotated(ring: &[GridXY]) -> Vec<GridXY> {
    let first = (0..ring.len()).min_by_key(|&i| ring[i]).unwrap_or(0);
    let mut out = ring.to_vec();
    out.rotate_left(first);
    out
}

fn canonical_lines(mut lines: Vec<Vec<GridXY>>) -> Shape {
    lines.sort();
    Shape::Lines(lines)
}

fn first_difference(reference: &Unit, unit: &Unit) -> String {
    let ids = |u: &Unit| u.iter().map(|(id, _)| *id).collect::<Vec<_>>();
    let (a, b) = (ids(reference), ids(unit));
    if let Some(id) = a.iter().find(|id| !b.contains(id)) {
        return format!("{id} only in the reference");
    }
    if let Some(id) = b.iter().find(|id| !a.contains(id)) {
        return format!("{id} only in the unit");
    }
    match reference.iter().zip(unit).find(|(x, y)| x != y) {
        Some(((id, _), _)) => format!("{id}: geometry differs"),
        None => format!(
            "{} features in the reference, {} in the unit",
            reference.len(),
            unit.len()
        ),
    }
}
