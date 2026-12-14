mod altitude;
mod attrs;
mod bind;
mod chain;
mod climate;
mod clock;
mod explain;
mod labels;
mod line;
mod order;
mod paths;
mod plan;
mod points;
mod relief;
mod row;
mod rule;
mod seams;
mod task;
mod unit;
mod views;
mod volume;
mod window;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use kiln_core::report::{DropReport, LabelReport, LayerReport, PhaseReport, Run, ZoomReport};
use kiln_core::{
    ALTITUDE_ZOOM, Bbox, Budget, Counter, Counts, DataSource, GeomKind, MAX_LAT, Node, Resources,
    WorldRect, ZoomRange, project,
};
use kiln_expr::Registry;
use kiln_pmtiles::{ArchiveMeta, ArchiveWriter, PmtilesError};
use kiln_profile::{Profile, Raised};
use kiln_store::{Extent, Store, StoreError};
use tessera::{Detail, Kind, LayerInfo, Manifest, SeamError, Side, TileBox};

pub use bind::{BindError, BoundProfile, bind, explain};

use crate::altitude::Altitudes;
use crate::clock::{FULL_ZOOM, MAX_SHIFT, Phase, Timed};
use crate::plan::{
    Task, bake_bound, bound_of, curve, plan, run_order, store_extent, tiles_in, zoom_range,
};
use crate::seams::Seams;
use crate::task::{
    Drops, LabelStats, RaisedStats, ReliefStats, SizeStats, TaskResult, TaskShared, run_task,
};
use crate::window::Interiors;

#[derive(Clone, Debug, PartialEq)]
pub struct BakeOptions {
    pub out: PathBuf,
    // Baked one after another into the one archive; their tiles never overlap.
    pub parts: Vec<BakePart>,
    pub resources: Resources,
    pub check_union: bool,
    pub check_seams: bool,
    // The folder of elevation files, `<kiln home>/elevation`; the bake reads them and never fetches.
    pub elevation: PathBuf,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BakePart {
    pub store: PathBuf,
    // None = 0..profile max_zoom.
    pub zooms: Option<ZoomRange>,
    // None = the store's extent.
    pub bbox: Option<Bbox>,
    // Listed in the manifest's detail: `bbox` lies on the tile edges of its first zoom.
    pub detail: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum BakeError {
    #[error(transparent)]
    Bind(#[from] BindError),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Archive(#[from] PmtilesError),
    #[error(transparent)]
    Manifest(#[from] tessera::Error),
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("tile {}, layer {layer}: {}", address(.tile), match .class {
        Some(c) => format!("class {c:?} is not in the layer's classes"),
        None => "a feature has no class".to_owned(),
    })]
    Class {
        tile: Node,
        layer: String,
        class: Option<String>,
    },
    #[error("tile {}: {source}", address(.tile))]
    Tile { tile: Node, source: tessera::Error },
    #[error("tile {}, layer {layer}: a polygon's triangles cover {covered}, not its {area} (doubled areas)", address(.tile))]
    Triangles {
        tile: Node,
        layer: String,
        covered: i128,
        area: i128,
    },
    #[error("tile {}, layer {layer}: a union of its shapes failed", address(.tile))]
    Union { tile: Node, layer: String },
    #[error("tiles {} and {} ({side:?} of the first) do not meet exactly: {source}", address(.a), address(.b))]
    Seam {
        a: Node,
        side: Side,
        b: Node,
        source: SeamError,
    },
    #[error("tile {}: a neighbour the bake covers was never baked, so their seam is unchecked", address(.tile))]
    Unchecked { tile: Node },
    #[error("the tiles meeting at the north-west corner of {} do not meet exactly: {source}", address(.corner))]
    Corner { corner: Node, source: SeamError },
    #[error("tile {}, layer {layer}: level {level} is outside -32768..=32767", address(.tile))]
    Level {
        tile: Node,
        layer: String,
        level: i64,
    },
    #[error("tile {}, layer {layer}: {}", address(.tile), match .rank {
        Some(r) => format!("rank {r} does not fit 0..=4294967295"),
        None => "a candidate has no rank".to_owned(),
    })]
    Rank {
        tile: Node,
        layer: String,
        rank: Option<i64>,
    },
    #[error("tile {}, layer {layer}: language {tag:?} is not in the profile's languages", address(.tile))]
    Language {
        tile: Node,
        layer: String,
        tag: String,
    },
    #[error("layer {layer}, zoom {zoom}: candidate {id} is in tiles {} and {}", address(.a), address(.b))]
    LabelTwice {
        layer: String,
        zoom: u8,
        id: u64,
        a: Node,
        b: Node,
    },
    #[error("{path}: {message}; a job's [ingest] elevation fetches the elevation files")]
    Elevation { path: PathBuf, message: String },
    #[error("layer {layer}: {count} classes with its view classes; a layer holds at most 256")]
    Classes { layer: String, count: usize },
    #[error(
        "layer {layer}: a border's perspective mode {mode:?} is neither accepted_by nor disputed_by"
    )]
    Mode { layer: String, mode: String },
}

fn address(t: &Node) -> String {
    format!("{}/{}/{}", t.z, t.x, t.y)
}

pub type Result<T, E = BakeError> = std::result::Result<T, E>;

// Bind and plan every part, then each part's tasks in parallel under the memory budget; every bake is full.
pub fn bake(
    opts: &BakeOptions,
    profile: &Profile,
    registry: &Registry,
    run: &mut Run,
) -> Result<()> {
    let stage = run.stage("bake.rules");
    let stores = opts
        .parts
        .iter()
        .map(|p| Store::open(&p.store))
        .collect::<Result<Vec<_>, _>>()?;
    let mut parts = Vec::with_capacity(stores.len());
    let mut zooms = Vec::with_capacity(stores.len());
    let mut missing = Vec::new();
    for (part, store) in opts.parts.iter().zip(&stores) {
        let reach = part.zooms.unwrap_or(ZoomRange {
            min: 0,
            max: profile.max_zoom,
        });
        let mut rules = bind(profile, store, registry, reach)?;
        rules.check_union(opts.check_union);
        if !rules.missing.is_empty() {
            let names: Vec<String> = rules.missing.iter().map(ToString::to_string).collect();
            missing.push(format!(
                "{}: {} not in the store, read by layers shown at zooms {}..={}; bound as null",
                part.store.display(),
                names.join(", "),
                reach.min,
                reach.max
            ));
        }
        zooms.push(zoom_range(part, &rules));
        parts.push(rules);
    }
    drop(stage);
    for note in missing {
        run.add_note(note);
    }
    let span = ZoomRange {
        min: zooms.iter().map(|z| z.min).min().unwrap_or(0),
        max: zooms.iter().map(|z| z.max).max().unwrap_or(0),
    };
    for (rules, &z) in parts.iter_mut().zip(&zooms) {
        rules.within(span, z);
    }
    let bounds: Vec<Option<WorldRect>> = opts
        .parts
        .iter()
        .zip(&stores)
        .map(|(p, store)| bake_bound(p, store))
        .collect();
    let views = {
        let _stage = run.stage("bake.views");
        views::find(&mut parts, &stores)?
    };
    for (rules, part) in parts.iter().zip(&opts.parts) {
        for (layer, count) in views::places_with_perspectives(rules) {
            run.add_note(format!(
                "layer {layer}: {count} places of {} carry a perspective",
                part.store.display()
            ));
        }
    }
    let mut manifest = manifest(&stores, opts, profile, &parts[0], &zooms, run.build());
    manifest.views = views;
    manifest.base_zoom = opts
        .parts
        .iter()
        .zip(&zooms)
        .filter(|(p, _)| !p.detail)
        .map(|(_, z)| z.max)
        .max()
        .unwrap_or(0);
    manifest.detail = opts
        .parts
        .iter()
        .zip(&zooms)
        .zip(&bounds)
        .filter(|((p, _), _)| p.detail)
        .map(|((_, z), &bound)| detail(z, bound))
        .collect();
    let tileset_meta = tileset_meta(&manifest)?;
    {
        let _stage = run.stage("bake.alongs");
        paths::find(&mut parts[0], 0);
    }
    let (mut tasks, first): (Vec<Vec<Task>>, _) = {
        let _stage = run.stage("bake.plan");
        rayon::join(
            || {
                parts
                    .iter()
                    .zip(&opts.parts)
                    .zip(zooms.iter().zip(&bounds))
                    .map(|((rules, p), (&z, &bound))| {
                        plan(rules, z, bound, if p.detail { z.min } else { 0 })
                    })
                    .collect()
            },
            || Interiors::new(&parts[0]),
        )
    };
    let mut first = Some(first);
    let mut order: Vec<(u8, u64, usize, usize)> = tasks
        .iter()
        .enumerate()
        .flat_map(|(p, ts)| {
            ts.iter()
                .enumerate()
                .map(move |(i, t)| (t.zoom, curve(t.node), p, i))
        })
        .collect();
    order.sort_unstable();
    for (index, &(_, _, p, i)) in order.iter().enumerate() {
        tasks[p][i].index = index;
    }
    if let Some(dir) = opts.out.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(dir).map_err(|source| BakeError::Io {
            path: dir.to_path_buf(),
            source,
        })?;
    }
    let writer = ArchiveWriter::create(&opts.out)?;
    let totals = Mutex::new(Totals {
        drops: vec![Drops::default(); parts[0].layer_count()],
        ..Totals::default()
    });
    let mut alone = 0;
    let mut corners = 0;
    for (p, (mut rules, tasks)) in parts.into_iter().zip(tasks).enumerate() {
        let (store, zooms, bound) = (&stores[p], zooms[p], bounds[p]);
        let altitude_bytes = if reads_altitude(profile, zooms) {
            let _stage = run.stage("bake.altitudes");
            let altitudes = Arc::new(Altitudes::load(&opts.elevation, bound)?);
            rules.altitudes(&altitudes);
            run.add_note(format!(
                "altitude_m: {} elevation files of zoom {ALTITUDE_ZOOM}",
                altitudes.files()
            ));
            altitudes.bytes()
        } else {
            0
        };
        if p > 0 {
            let _stage = run.stage("bake.alongs");
            paths::find(&mut rules, p);
        }
        let seams = opts
            .check_seams
            .then(|| Seams::new(&manifest, bound, store_extent(store)));
        let interiors = match first.take() {
            Some(interiors) => interiors,
            None => {
                let _stage = run.stage("bake.interiors");
                Interiors::new(&rules)
            }
        };
        let memory = (opts.resources.memory_mb() << 20)
            .saturating_sub(interiors.bytes())
            .saturating_sub(altitude_bytes)
            .max(1);
        let budget = Budget::new(memory);
        alone += tasks.iter().filter(|t| t.bytes >= memory).count();
        {
            let _stage = run.stage("bake.tasks");
            let shared = TaskShared {
                rules: &rules,
                interiors: &interiors,
                bound,
                manifest: &manifest,
                seams: seams.as_ref(),
                writer: &writer,
                elevation: &opts.elevation,
            };
            budget.each(
                &run_order(&tasks),
                |t| t.bytes,
                |&t| {
                    let r = run_task(&shared, t)?;
                    totals
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .add(&r);
                    Ok::<_, BakeError>(())
                },
            )?;
        }
        if let Some(seams) = seams {
            corners += seams.finish()?;
        }
    }
    if opts.check_seams {
        run.add_note(format!("{corners} tile corners checked"));
    }
    let Totals {
        counts,
        zoom_counts,
        timed,
        sizes,
        drops,
        labels,
        raised,
        mut sightings,
        relief,
    } = totals.into_inner().unwrap_or_else(PoisonError::into_inner);
    once_per_zoom(&manifest, &mut sightings)?;
    run.add_counts(&counts);
    run.add_layers(layer_reports(&manifest, sizes));
    for note in relief_notes(&manifest, &relief) {
        run.add_note(note);
    }
    run.add_labels(label_reports(&manifest, labels));
    for note in raised_notes(&manifest, &raised) {
        run.add_note(note);
    }
    run.add_drops(drop_reports(&manifest, &drops));
    run.add_zooms(zoom_reports(&zoom_counts));
    run.add_phases(phase_reports(&manifest, &timed));
    if alone > 0 {
        run.add_note(format!(
            "{alone} tasks estimated above the memory budget ran alone"
        ));
    }
    run.add_note(format!(
        "bake.ns.*: thread wall time. bake.ns.task covers whole tasks and bake.ns.window their \
         windows, both measured in every task; the unit phases are sampled: every unit at zooms \
         up to {FULL_ZOOM}, above that the units of one tile in 2^(z - {FULL_ZOOM}) (at most 1 in \
         2^{MAX_SHIFT}) picked by a hash of the tile id, scaled by that rate (units.timed counts \
         them). find: window cells, block and piece box tests and interior records in units \
         (finding in all = window + find); polygons: class rules, common-path ring, clip, snap, \
         validity; union: clustering and every union, in repair, merge and the yield cut of volumes; merge: merge groups \
         without the union; lines: line class rules, strokes, chains, spans, clip, snap; points: \
         point class rules, point tests, label grid; attributes: attribute columns and feature \
         ids; order; shapes: cells and triangles. The phases partition the units' time; the rest \
         of bake.ns.task is the window, the quiet-node tests of the descent, bake.ns.encode (every \
         tile checked and encoded) and bake.ns.seams (tile edges kept and every seam checked)."
    ));

    let meta = archive_meta(profile, &stores, opts, tileset_meta, span, run.build());
    writer.finish(&meta, run)?;
    Ok(())
}

// The part's box as the tiles of its first zoom it covers.
fn detail(zooms: &ZoomRange, bound: Option<WorldRect>) -> Detail {
    let z = zooms.min;
    let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
    for t in tiles_in(z, bound) {
        (x0, y0, x1, y1) = (x0.min(t.x), y0.min(t.y), x1.max(t.x), y1.max(t.y));
    }
    Detail {
        r#box: TileBox {
            zoom: z,
            x0,
            y0,
            x1,
            y1,
        },
        max_zoom: zooms.max,
    }
}

// `rules` is any part's: every part has the same layers.
fn manifest(
    stores: &[Store],
    opts: &BakeOptions,
    profile: &Profile,
    rules: &BoundProfile<'_>,
    zooms: &[ZoomRange],
    build: [u8; 32],
) -> Manifest {
    let mut h = blake3::Hasher::new();
    h.update(&build);
    h.update(format!("{profile:?}").as_bytes());
    for ((store, part), z) in stores.iter().zip(&opts.parts).zip(zooms) {
        h.update(&store.manifest().root.to_le_bytes());
        h.update(&[z.min, z.max]);
        h.update(format!("{:?}", part.bbox).as_bytes());
    }
    let stamp = u64::from_le_bytes(h.finalize().as_bytes()[..8].try_into().expect("8 bytes"));
    let layers = rules
        .layers
        .iter()
        .map(|l| LayerInfo {
            name: l.name.clone(),
            kind: match l.kind {
                _ if l.raised == Some(Raised::Volumes) => Kind::Volumes,
                _ if l.raised == Some(Raised::Models) => Kind::Models,
                _ if l.labels => Kind::Labels,
                GeomKind::Line => Kind::Lines,
                _ => Kind::Shapes,
            },
            min_zoom: l.min_zoom,
            max_zoom: l.max_zoom,
            classes: l.classes.clone(),
            disputed: l.disputed.clone(),
            spacing_px: l.spacing_px,
            cells: None,
        })
        .collect();
    let mut manifest = Manifest::new(stamp, layers);
    if let (Some(r), Some(source)) = (rules.relief, &profile.relief) {
        manifest.layers.push(LayerInfo {
            name: source.name.clone(),
            kind: Kind::Relief,
            min_zoom: r.min_zoom,
            max_zoom: r.max_zoom,
            classes: Vec::new(),
            disputed: Default::default(),
            spacing_px: None,
            cells: Some(r.cells),
        });
    }
    manifest.languages = rules.languages.clone();
    let held: BTreeSet<DataSource> = stores
        .iter()
        .flat_map(|s| s.manifest().datasets.keys())
        .map(|id| id.ty.data_source())
        .chain([DataSource::KoppenGeiger, DataSource::TerrainTiles])
        .collect();
    let used: BTreeSet<DataSource> = profile
        .layers
        .iter()
        .filter(|l| rules.layers.iter().any(|o| o.name == l.name))
        .flat_map(|l| l.sources.iter().copied())
        .filter(|s| held.contains(s))
        .chain(rules.relief.map(|_| DataSource::TerrainTiles))
        .collect();
    manifest.credits = profile
        .credits
        .iter()
        .filter(|(s, _)| used.contains(s))
        .map(|(_, c)| c.clone())
        .collect();
    manifest
}

// The elevation files the relief tiles of every part's box and zooms and the altitude_m lookups read, sorted by z, x, y.
pub fn elevation_tiles(opts: &BakeOptions, profile: &Profile) -> Result<Vec<Node>> {
    let mut out: Vec<Node> = Vec::new();
    for part in &opts.parts {
        let bound = bound_of(part.bbox, &kiln_store::Manifest::read(&part.store)?.extent);
        if let Some(r) = &profile.relief {
            let (min, max) = match part.zooms {
                Some(z) => (r.min_zoom.max(z.min), r.max_zoom.min(z.max)),
                None => (r.min_zoom, r.max_zoom),
            };
            out.extend(
                (min..=max)
                    .flat_map(|z| tiles_in(z, bound))
                    .flat_map(|t| relief::sources(t, r.cells)),
            );
        }
        let zooms = part.zooms.unwrap_or(ZoomRange {
            min: 0,
            max: profile.max_zoom,
        });
        if reads_altitude(profile, zooms) {
            out.extend(tiles_in(ALTITUDE_ZOOM, bound));
        }
    }
    out.sort_unstable_by_key(|t| (t.z, t.x, t.y));
    out.dedup();
    Ok(out)
}

fn reads_altitude(profile: &Profile, zooms: ZoomRange) -> bool {
    profile.layers.iter().any(|l| {
        l.sources.contains(&DataSource::TerrainTiles)
            && l.min_zoom <= zooms.max
            && l.max_zoom >= zooms.min
    })
}

#[derive(Default)]
struct Totals {
    counts: Counts,
    zoom_counts: BTreeMap<u8, Counts>,
    timed: BTreeMap<(u8, u16), Timed>,
    sizes: BTreeMap<(u16, u8), SizeStats>,
    drops: Vec<Drops>,
    labels: BTreeMap<(u16, u8), LabelStats>,
    raised: BTreeMap<(u16, u8), RaisedStats>,
    // (layer, zoom, candidate id, tile Hilbert index).
    sightings: Vec<(u16, u8, u64, u64)>,
    relief: BTreeMap<u8, ReliefStats>,
}

impl Totals {
    fn add(&mut self, r: &TaskResult) {
        self.counts += &r.counts;
        *self.zoom_counts.entry(r.zoom).or_default() += &r.counts;
        for (layer, t) in (0u16..).zip(&r.timed).filter(|(_, t)| t.units > 0) {
            *self.timed.entry((r.zoom, layer)).or_default() += t;
        }
        for (total, d) in self.drops.iter_mut().zip(&r.drops) {
            total.merge(*d);
        }
        for (layer, stats) in (0u16..).zip(&r.sizes).filter(|(_, s)| s.units > 0) {
            self.sizes.entry((layer, r.zoom)).or_default().merge(stats);
        }
        for (layer, stats) in (0u16..).zip(&r.labels).filter(|(_, s)| s.candidates > 0) {
            self.labels.entry((layer, r.zoom)).or_default().merge(stats);
        }
        for (layer, stats) in (0u16..).zip(&r.raised).filter(|(_, s)| !s.is_empty()) {
            self.raised
                .entry((layer, r.zoom))
                .or_default()
                .merge(*stats);
        }
        self.sightings.extend(
            r.sightings
                .iter()
                .map(|&(layer, id, tile)| (layer, r.zoom, id, tile)),
        );
        if r.relief.tiles > 0 {
            self.relief.entry(r.zoom).or_default().merge(r.relief);
        }
    }
}

fn once_per_zoom(manifest: &Manifest, sightings: &mut [(u16, u8, u64, u64)]) -> Result<()> {
    sightings.sort_unstable();
    let key = |s: &(u16, u8, u64, u64)| (s.0, s.1, s.2);
    match sightings.windows(2).find(|w| key(&w[0]) == key(&w[1])) {
        None => Ok(()),
        Some(w) => {
            let (layer, zoom, id, a) = w[0];
            let tile = |h: u64| Node::from_hilbert(zoom, h);
            Err(BakeError::LabelTwice {
                layer: manifest.layers[usize::from(layer)].name.clone(),
                zoom,
                id,
                a: tile(a),
                b: tile(w[1].3),
            })
        }
    }
}

fn label_reports(manifest: &Manifest, labels: BTreeMap<(u16, u8), LabelStats>) -> Vec<LabelReport> {
    let by_tag = |counts: &[u64]| {
        (manifest.languages.iter().cloned())
            .zip(counts.iter().copied())
            .collect()
    };
    labels
        .into_iter()
        .map(|((layer, zoom), s)| LabelReport {
            layer: manifest.layers[usize::from(layer)].name.clone(),
            zoom,
            candidates: s.candidates,
            paths: s.paths,
            path_points: s.path_points,
            names: by_tag(&s.names),
            name_bytes: by_tag(&s.name_bytes),
            codes: s.codes,
            bytes: s.bytes,
        })
        .collect()
}

fn raised_notes(manifest: &Manifest, raised: &BTreeMap<(u16, u8), RaisedStats>) -> Vec<String> {
    raised
        .iter()
        .map(|(&(layer, zoom), s)| {
            let l = &manifest.layers[usize::from(layer)];
            let what = match l.kind {
                Kind::Volumes => format!(
                    "{} volumes, {} corners, {} walls, {} triangles, {} dropped flat, {} heights clamped, {} yielded, {} covered",
                    s.volumes,
                    s.corners,
                    s.walls,
                    s.triangles,
                    s.dropped,
                    s.clamped,
                    s.yielded,
                    s.covered
                ),
                _ => format!("{} rows, {} sizes clamped", s.rows, s.clamped),
            };
            format!("layer {}, zoom {zoom}: {what}, {} bytes", l.name, s.bytes)
        })
        .collect()
}

fn relief_notes(manifest: &Manifest, relief: &BTreeMap<u8, ReliefStats>) -> Vec<String> {
    let Some(r) = manifest.layers.iter().find(|l| l.kind == Kind::Relief) else {
        return Vec::new();
    };
    let name = &r.name;
    relief
        .iter()
        .map(|(zoom, s)| {
            format!(
                "layer {name}, zoom {zoom}: {} tiles, {} source decodes",
                s.tiles, s.decodes
            )
        })
        .collect()
}

// The manifest as the archive's metadata, only after the manifest's own checks.
fn tileset_meta(
    manifest: &Manifest,
) -> Result<serde_json::Map<String, serde_json::Value>, tessera::Error> {
    match serde_json::from_slice(&manifest.to_json()?)? {
        serde_json::Value::Object(map) => Ok(map),
        _ => Ok(serde_json::Map::new()),
    }
}

fn archive_meta(
    profile: &Profile,
    stores: &[Store],
    opts: &BakeOptions,
    tileset: serde_json::Map<String, serde_json::Value>,
    zooms: ZoomRange,
    build: [u8; 32],
) -> ArchiveMeta {
    let world = Bbox {
        min_lon: -180.0,
        min_lat: -MAX_LAT,
        max_lon: 180.0,
        max_lat: MAX_LAT,
    };
    let bounds = stores
        .iter()
        .zip(&opts.parts)
        .map(|(store, part)| {
            let manifest = store.manifest();
            part.bbox
                .or(match manifest.extent {
                    Extent::Bbox(b) => Some(b),
                    Extent::Planet => None,
                })
                .or(manifest.bounds)
                .unwrap_or(world)
        })
        .reduce(|a, b| Bbox {
            min_lon: a.min_lon.min(b.min_lon),
            min_lat: a.min_lat.min(b.min_lat),
            max_lon: a.max_lon.max(b.max_lon),
            max_lat: a.max_lat.max(b.max_lat),
        })
        .unwrap_or(world);
    let mut extra = match serde_json::to_value(&profile.metadata) {
        Ok(serde_json::Value::Object(map)) => map,
        _ => serde_json::Map::new(),
    };
    extra.extend(tileset);
    ArchiveMeta {
        name: profile.name.clone(),
        min_zoom: zooms.min,
        max_zoom: zooms.max,
        bounds,
        center_zoom: center_zoom(&bounds),
        extra,
        engine_build: build,
        store_roots: stores.iter().map(|s| s.manifest().root).collect(),
    }
}

// Saturates: a point box gives 255, a box wider than the world 0.
fn center_zoom(b: &Bbox) -> u8 {
    const WORLD: f64 = 4_294_967_296.0;
    let (top_left, bottom_right) = (project(b.min_lon, b.max_lat), project(b.max_lon, b.min_lat));
    let w = (bottom_right.x as f64 - top_left.x as f64) / WORLD;
    let h = (f64::from(bottom_right.y) - f64::from(top_left.y)) / WORLD;
    (-kiln_math::log2(w.max(h))).floor() as u8
}

// The counters of each zoom's tasks; every one listed, zeros too, so reports compare by key.
const ZOOM_COUNTERS: [Counter; 43] = [
    Counter::Tasks,
    Counter::TilesOut,
    Counter::TaskBytes,
    Counter::TaskPieces,
    Counter::TaskEstimate,
    Counter::UnitsComputed,
    Counter::UnitsFill,
    Counter::UnitsEmpty,
    Counter::UnitsTimed,
    Counter::FeaturesOut,
    Counter::VerticesOut,
    Counter::TrianglesOut,
    Counter::WindowShards,
    Counter::BlocksTested,
    Counter::BlocksOpened,
    Counter::PiecesTested,
    Counter::PiecesHit,
    Counter::PathCommon,
    Counter::PathGeneral,
    Counter::PathSlow,
    Counter::PathSkippedFeatures,
    Counter::UnionCalls,
    Counter::NsTask,
    Counter::NsWindow,
    Counter::NsFind,
    Counter::NsPolygons,
    Counter::NsUnion,
    Counter::NsMerge,
    Counter::NsLines,
    Counter::NsPoints,
    Counter::NsAttributes,
    Counter::NsOrder,
    Counter::NsShapes,
    Counter::NsEncode,
    Counter::NsSeams,
    Counter::FeaturesRepaired,
    Counter::SeamsCompared,
    Counter::SeamSteps,
    Counter::SeamsExcused,
    Counter::SeamExcusedSteps,
    Counter::WorldEdgeExcused,
    Counter::WorldEdgeExcusedSteps,
    Counter::CellsRepaired,
];

fn zoom_reports(per: &BTreeMap<u8, Counts>) -> Vec<ZoomReport> {
    per.iter()
        .map(|(&zoom, c)| ZoomReport {
            zoom,
            counters: ZOOM_COUNTERS
                .iter()
                .map(|&k| (k.name().to_owned(), c[k]))
                .collect(),
        })
        .collect()
}

fn phase_reports(manifest: &Manifest, timed: &BTreeMap<(u8, u16), Timed>) -> Vec<PhaseReport> {
    timed
        .iter()
        .map(|(&(zoom, layer), t)| PhaseReport {
            zoom,
            layer: manifest.layers[usize::from(layer)].name.clone(),
            units_timed: t.units,
            ns: Phase::ALL
                .iter()
                .zip(&t.ns)
                .map(|(p, &n)| (p.name().to_owned(), n))
                .collect(),
        })
        .collect()
}

fn layer_reports(manifest: &Manifest, sizes: BTreeMap<(u16, u8), SizeStats>) -> Vec<LayerReport> {
    sizes
        .into_iter()
        .map(|((layer, zoom), s)| LayerReport {
            layer: manifest.layers[usize::from(layer)].name.clone(),
            zoom,
            units: s.units,
            bytes_total: s.total,
            bytes_max: s.max,
            bytes_p99: s.p99(),
        })
        .collect()
}

fn drop_reports(manifest: &Manifest, drops: &[Drops]) -> Vec<DropReport> {
    manifest
        .layers
        .iter()
        .filter(|l| l.kind != Kind::Relief)
        .zip(drops)
        .map(|(l, d)| DropReport {
            layer: l.name.clone(),
            class_runs: d.class_runs,
            where_evals: d.where_evals,
            feature_zoom_evals: d.feature_zoom_evals,
            label_grid_points: d.label_grid_points,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use kiln_core::{BASE_LEVEL, DataType, DatasetId};
    use kiln_profile::{LayerSource, ProfileError};
    use kiln_settings::IngestSettings;
    use kiln_store::StoreBuilder;
    use tessera::Credit;

    use super::*;

    #[test]
    fn climate_credit_is_required_used_and_carried_into_the_manifest() {
        // The Köppen–Geiger grid is CC BY 4.0: whatever reads climate credits it, in the profile and in the baked manifest.
        let koppen = Credit {
            text: "Köppen–Geiger: Beck et al. (2023), CC BY 4.0".to_owned(),
            link: "https://doi.org/10.1038/s41597-023-02549-6".to_owned(),
        };
        let profile = |credited: bool, class: &str| {
            let mut b = Profile::builder("test").credit(
                DataSource::Overture,
                "© Overture Maps Foundation",
                "https://overturemaps.org",
            );
            if credited {
                b = b.credit(DataSource::KoppenGeiger, &koppen.text, &koppen.link);
            }
            let land = DatasetId::new(DataType::Land, GeomKind::Polygon);
            b.layer(LayerSource::new("trees", [land]).class(class, ["a", "b"]))
                .compile(&Registry::builtin())
        };
        let refused = |r: Result<Profile, ProfileError>, why: &str| {
            let message = r.expect_err("refused").to_string();
            assert!(message.ends_with(why), "{message}");
        };
        let reads = "climate == 'Csa' ? 'a' : 'b'";
        refused(
            profile(false, reads),
            "credits.koppen_geiger is missing: layer \"trees\" reads it",
        );
        refused(
            profile(true, "'a'"),
            "credits.koppen_geiger is unused: no layer reads it",
        );

        let profile = profile(true, reads).unwrap();
        let dir = std::env::temp_dir().join(format!("kiln-credit-{}", std::process::id()));
        let mut stored = kiln_store::Manifest {
            format: 0,
            engine_build: [0; 32],
            release: String::new(),
            extent: Extent::Planet,
            bounds: None,
            base_level: BASE_LEVEL,
            root: 0,
            limits: IngestSettings::load(None).unwrap().limits,
            sources: Vec::new(),
            datasets: BTreeMap::new(),
        };
        StoreBuilder::create(&dir, &[])
            .unwrap()
            .finish(&mut stored)
            .unwrap();
        let stores = [Store::open(&dir).unwrap()];
        let zooms = ZoomRange { min: 0, max: 15 };
        let rules = bind(&profile, &stores[0], &Registry::builtin(), zooms).unwrap();
        let opts = BakeOptions {
            out: PathBuf::new(),
            parts: vec![BakePart {
                store: dir.clone(),
                zooms: Some(zooms),
                bbox: None,
                detail: false,
            }],
            resources: Resources::default(),
            check_union: true,
            check_seams: true,
            elevation: PathBuf::new(),
        };
        let baked = manifest(&stores, &opts, &profile, &rules, &[zooms], [0; 32]);
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(baked.credits, [koppen]);
    }
}
