use std::collections::BTreeMap;
use std::ops::Range;
use std::path::Path;

use arrow_array::{ArrayRef, RecordBatch};
use kiln_core::report::{Counters, Run};
use kiln_core::{
    BASE_LEVEL, ClassCode, ClassKey, DatasetId, GeomKind, GersId, KeepZoom, Node, OvertureType,
    WorldXY, project, unproject,
};
use kiln_geom::{PartGeom, PieceSink, PolygonGeom, cut, dp_keep, interior_nodes};
use kiln_settings::{AttrKind, IngestSettings, Limits};
use kiln_store::{AttrValue, PartRole, PartRow};
use rayon::prelude::*;

use crate::plan::IngestPlan;
use crate::records::{
    FeatureRec, InteriorRec, JunctionMark, LineRec, PieceRec, RangedValue, SegmentRec,
};
use crate::runs::{RunWriter, Sorter};
use crate::shared::{RingRec, rings_file};
use crate::source::{Geometry, OpenFile, attr_value, bytes_at, ranged_values, str_at};
use crate::{Facts, IngestCtx, IngestError, Pass, Result, WholeFeature, WholePart, WorkFile};

const EARTH_RADIUS_M: f64 = 6_371_008.8;

// Decode, project, clean, orient, facts; pieces of unshared polygons and points, whole features and segments of shared datasets, line records.
pub(crate) fn run(ctx: &IngestCtx, run: &mut Run) -> Result<()> {
    let plan = IngestPlan::load(ctx)?;
    let mapper = Mapper::new(ctx, &plan, None);
    let budget = (ctx.memory_mb << 20) / 2 / 5;
    let shared = shared_datasets(&ctx.settings);
    let mut store = StoreSorters::new(&ctx.work_dir, budget);
    let mut whole = WholeSink::new(&ctx.work_dir, &shared, budget)?;
    let mut lines = Sorter::<LineRec>::new(&ctx.work_dir, budget);
    let limits = &ctx.settings.limits;
    let shared_code = |ds: DatasetId| shared.iter().find(|(_, d)| *d == ds).map(|(code, _)| *code);
    let mut counters = each_unit(
        &mapper,
        &plan,
        |m| {
            let (shared_whole, plain): (Vec<_>, Vec<_>) = m
                .whole
                .into_iter()
                .partition(|wf| shared_code(wf.ds).is_some());
            let cuts = plain
                .into_par_iter()
                .map_init(PieceSink::default, |sink, mut wf| {
                    keep_feature(&mut wf, &[], limits);
                    let code = ctx.dataset_code(wf.ds);
                    let class = class_code(&plan, &wf)?;
                    Ok(cut_feature(wf, code, class, limits.max_zoom, sink))
                })
                .collect::<Result<Vec<_>>>()?;
            Ok((
                cuts,
                WholeSink::split(shared_whole, shared_code, true),
                m.lines,
            ))
        },
        |(cuts, shared_out, unit_lines)| {
            cuts.into_iter().try_for_each(|c| store.push(c))?;
            whole.push(shared_out)?;
            unit_lines.into_iter().try_for_each(|l| lines.push(l))
        },
    )?;
    store.finish(ctx, Pass::Map, &mut counters)?;
    whole.finish()?;
    lines.finish(&ctx.work_file(WorkFile::Lines))?;
    run.add_counters(&counters);
    Ok(())
}

pub(crate) fn bump(counters: &mut Counters, key: &'static str, n: u64) {
    if n > 0 {
        *counters.entry(key).or_default() += n;
    }
}

pub(crate) fn is_shared(limits: &Limits, ds: DatasetId) -> bool {
    ds.kind == GeomKind::Polygon && limits.shared_stretches.contains(&ds)
}

// Enabled datasets whose shared borders are simplified once, with their codes, in code order.
pub(crate) fn shared_datasets(settings: &IngestSettings) -> Vec<(u8, DatasetId)> {
    settings
        .datasets
        .keys()
        .filter(|ds| is_shared(&settings.limits, **ds))
        .filter_map(|ds| Some((settings.dataset_code(*ds)?, *ds)))
        .collect()
}

pub(crate) fn class_code(plan: &IngestPlan, wf: &WholeFeature) -> Result<ClassCode> {
    plan.class_code(wf.ds, &wf.class).ok_or_else(|| {
        IngestError::Source(format!(
            "{}: class {:?} is not in the plan",
            wf.ds, wf.class
        ))
    })
}

// 62-bit Hilbert index of a world point, the east edge read as the west edge.
pub(crate) fn tiebreak(p: WorldXY) -> u64 {
    let p = p.wrapped();
    Node {
        z: 31,
        x: (p.x >> 1) as u32,
        y: p.y >> 1,
    }
    .hilbert()
}

// One row group of one file.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Unit {
    pub file: usize,
    pub row_group: usize,
}

// One unit's features after decode, projection and cleaning.
#[derive(Default)]
pub(crate) struct Mapped {
    // Polygons and points, in row order; vertex keeps not yet computed.
    pub whole: Vec<WholeFeature>,
    pub lines: Vec<LineRec>,
    pub counters: Counters,
}

// Runs `work` on every unit in parallel windows and feeds the results to `sink` in unit order.
pub(crate) fn each_unit<T: Send>(
    mapper: &Mapper,
    plan: &IngestPlan,
    work: impl Fn(Mapped) -> Result<T> + Sync,
    mut sink: impl FnMut(T) -> Result<()>,
) -> Result<Counters> {
    let units: Vec<Unit> = plan
        .files()
        .iter()
        .enumerate()
        .flat_map(|(file, f)| {
            f.row_groups
                .iter()
                .map(move |&row_group| Unit { file, row_group })
        })
        .collect();
    let window = rayon::current_num_threads() * 2;
    let mut open: BTreeMap<usize, OpenFile> = BTreeMap::new();
    let mut counters = Counters::new();
    for chunk in units.chunks(window) {
        open.retain(|&f, _| f >= chunk[0].file);
        let mut wanted: Vec<usize> = chunk.iter().map(|u| u.file).collect();
        wanted.dedup();
        wanted.retain(|f| !open.contains_key(f));
        let loaded = wanted
            .into_par_iter()
            .map(|f| Ok((f, OpenFile::open(&plan.files()[f].file)?)))
            .collect::<Result<Vec<_>>>()?;
        open.extend(loaded);
        let outs = chunk
            .par_iter()
            .map(|u| {
                let ty = plan.files()[u.file].file.ty;
                let mut mapped = mapper.read(&open[&u.file], ty, u.row_group)?;
                let c = std::mem::take(&mut mapped.counters);
                Ok((c, work(mapped)?))
            })
            .collect::<Result<Vec<_>>>()?;
        for (c, out) in outs {
            c.into_iter().for_each(|(k, n)| bump(&mut counters, k, n));
            sink(out)?;
        }
    }
    Ok(counters)
}

struct AttrPath {
    root: String,
    tail: Vec<String>,
    kind: AttrKind,
}

impl AttrPath {
    fn new(path: &str, kind: AttrKind) -> AttrPath {
        let mut parts = path.split('.').map(str::to_owned);
        AttrPath {
            root: parts.next().unwrap_or_default(),
            tail: parts.collect(),
            kind,
        }
    }
}

struct DatasetPaths {
    code: u8,
    attrs: Vec<AttrPath>,
    ranged: Vec<AttrPath>,
}

// Reads units into whole features and line records for the enabled datasets (or only `only`).
pub(crate) struct Mapper<'a> {
    ctx: &'a IngestCtx,
    plan: &'a IngestPlan,
    only: Option<DatasetId>,
    datasets: BTreeMap<DatasetId, DatasetPaths>,
}

impl<'a> Mapper<'a> {
    pub fn new(ctx: &'a IngestCtx, plan: &'a IngestPlan, only: Option<DatasetId>) -> Mapper<'a> {
        let datasets = ctx
            .settings
            .datasets
            .iter()
            .map(|(ds, s)| {
                let paths = |specs: &[kiln_settings::AttributeSpec]| {
                    specs
                        .iter()
                        .map(|a| AttrPath::new(&a.path, a.kind))
                        .collect()
                };
                let p = DatasetPaths {
                    code: ctx.dataset_code(*ds),
                    attrs: paths(&s.attributes),
                    ranged: paths(&s.range_attributes),
                };
                (*ds, p)
            })
            .collect();
        Mapper {
            ctx,
            plan,
            only,
            datasets,
        }
    }

    fn read(&self, file: &OpenFile, ty: OvertureType, rg: usize) -> Result<Mapped> {
        let of_type = || self.datasets.iter().filter(move |(ds, _)| ds.ty == ty);
        let mut roots = vec!["id", "geometry", "subtype", "class"];
        for (_, p) in of_type() {
            roots.extend(p.attrs.iter().chain(&p.ranged).map(|a| a.root.as_str()));
        }
        roots.sort_unstable();
        roots.dedup();
        let mut out = Mapped::default();
        let mut geom = Geometry::default();
        for batch in file.read(rg, &roots)? {
            self.batch(&batch?, ty, &mut geom, &mut out)?;
        }
        Ok(out)
    }

    fn batch(
        &self,
        batch: &RecordBatch,
        ty: OvertureType,
        geom: &mut Geometry,
        out: &mut Mapped,
    ) -> Result<()> {
        let column = |name: &str| {
            batch
                .column_by_name(name)
                .ok_or_else(|| IngestError::Source(format!("{}: no `{name}` column", ty.name())))
        };
        let ids = column("id")?;
        let geometries = column("geometry")?;
        let subtype = batch.column_by_name("subtype");
        let class = batch.column_by_name("class");
        let limits = &self.ctx.settings.limits;
        for row in 0..batch.num_rows() {
            bump(&mut out.counters, "features.read", 1);
            let Some(id) = str_at(ids.as_ref(), row).and_then(|s| s.parse::<GersId>().ok()) else {
                bump(&mut out.counters, "dropped.bad_id", 1);
                continue;
            };
            let decoded = bytes_at(geometries.as_ref(), row).is_some_and(|wkb| geom.decode(wkb));
            let Some(kind) = geom.kind.filter(|_| decoded) else {
                bump(&mut out.counters, "dropped.bad_geometry", 1);
                continue;
            };
            let ds = DatasetId { ty, kind };
            if self.only.is_some_and(|o| o != ds) {
                continue;
            }
            let Some(paths) = self.datasets.get(&ds) else {
                bump(&mut out.counters, "dropped.dataset_disabled", 1);
                continue;
            };
            if self.ctx.opts.bbox.is_some_and(|b| !geom.intersects(&b)) {
                bump(&mut out.counters, "dropped.outside_extent", 1);
                continue;
            }
            let at =
                |c: Option<&ArrayRef>| c.and_then(|c| str_at(c.as_ref(), row)).map(str::to_owned);
            let key = ClassKey {
                subtype: at(subtype),
                class: at(class),
            };
            let attrs = |list: &[AttrPath]| -> Vec<Option<AttrValue>> {
                list.iter()
                    .map(|a| {
                        let root = batch.column_by_name(&a.root)?;
                        attr_value(root.as_ref(), row, &a.tail, a.kind)
                    })
                    .collect()
            };
            if kind == GeomKind::Line {
                // Each part of a multi-part line is its own record, named (id, part index).
                let parts: Vec<(u32, Vec<WorldXY>)> = (0u32..)
                    .zip(&geom.parts)
                    .map(|(k, r)| (k, line_xy(&geom.xy[r.clone()])))
                    .filter(|(_, xy)| xy.len() >= 2)
                    .collect();
                if parts.is_empty() {
                    bump(&mut out.counters, "dropped.degenerate", 1);
                    continue;
                }
                let class = self.plan.class_code(ds, &key).ok_or_else(|| {
                    IngestError::Source(format!("{ds}: class {key:?} is not in the plan"))
                })?;
                let mut ranged = Vec::new();
                for (i, a) in paths.ranged.iter().enumerate() {
                    if let Some(root) = batch.column_by_name(&a.root) {
                        let attr = u16::try_from(i).unwrap_or(u16::MAX);
                        ranged_values(root.as_ref(), row, &a.tail, a.kind, attr, &mut ranged);
                    }
                }
                let values = attrs(&paths.attrs);
                for (source_part, xy) in parts {
                    out.lines.push(line_rec(
                        paths.code,
                        (id, source_part),
                        class,
                        values.clone(),
                        ranged.clone(),
                        xy,
                        limits.stroke_join_level,
                    ));
                }
                continue;
            }
            let parts = whole_parts(geom);
            if parts.is_empty() {
                bump(&mut out.counters, "dropped.degenerate", 1);
                continue;
            }
            out.whole.push(WholeFeature {
                ds,
                id,
                source_part: 0,
                class: key,
                attrs: attrs(&paths.attrs),
                ranges: Vec::new(),
                facts: facts(&parts),
                parts,
            });
        }
        Ok(())
    }
}

fn line_rec(
    ds: u8,
    (id, source_part): (GersId, u32),
    class: ClassCode,
    attrs: Vec<Option<AttrValue>>,
    ranged: Vec<RangedValue>,
    xy: Vec<WorldXY>,
    join_level: u8,
) -> LineRec {
    LineRec {
        ds,
        join_cell: Node::at(join_level, xy[0]).hilbert(),
        id,
        source_part,
        class,
        attrs,
        ranged,
        xy,
    }
}

fn line_xy(coords: &[[f64; 2]]) -> Vec<WorldXY> {
    let mut xy: Vec<WorldXY> = coords.iter().map(|c| project(c[0], c[1])).collect();
    xy.dedup();
    xy
}

// Polygon rings (cleaned, oriented, unclosed; a polygon without its outer ring is dropped) or points.
fn whole_parts(geom: &Geometry) -> Vec<WholePart> {
    let mut parts = Vec::new();
    let part = |role, polygon, xy| WholePart {
        role,
        polygon,
        xy,
        keep: None,
        vertex_keep: Vec::new(),
    };
    if geom.kind == Some(GeomKind::Point) {
        for range in &geom.parts {
            let [lon, lat] = geom.xy[range.start];
            let i = parts.len() as u32;
            parts.push(part(PartRole::Point, i, vec![project(lon, lat)]));
        }
        return parts;
    }
    for polygon in &geom.polygons {
        let first = parts.len() as u32;
        for (k, ring) in geom.parts[polygon.clone()].iter().enumerate() {
            let outer = k == 0;
            let Some(xy) = ring_xy(&geom.xy[ring.clone()], outer) else {
                if outer {
                    break;
                }
                continue;
            };
            let role = if outer {
                PartRole::Outer
            } else {
                PartRole::Inner
            };
            parts.push(part(role, first, xy));
        }
    }
    parts
}

// Projected, without repeated or closing vertices, outer rings positive in y-down (clockwise); None under 3 distinct vertices.
fn ring_xy(coords: &[[f64; 2]], outer: bool) -> Option<Vec<WorldXY>> {
    let mut xy = line_xy(coords);
    while xy.len() > 1 && xy.first() == xy.last() {
        xy.pop();
    }
    let second = xy.iter().find(|v| **v != xy[0])?;
    xy.iter().find(|v| **v != xy[0] && *v != second)?;
    let area = signed_area2(&xy);
    if area != 0 && (area > 0) != outer {
        xy[1..].reverse();
    }
    Some(xy)
}

// Twice the signed shoelace area in world units^2, exact.
fn signed_area2(xy: &[WorldXY]) -> i128 {
    let o = xy[0];
    let rel = |p: WorldXY| {
        (
            i128::from(p.x) - i128::from(o.x),
            i128::from(p.y) - i128::from(o.y),
        )
    };
    let n = xy.len();
    (0..n)
        .map(|i| {
            let (x0, y0) = rel(xy[i]);
            let (x1, y1) = rel(xy[(i + 1) % n]);
            x0 * y1 - x1 * y0
        })
        .sum()
}

// Planar size on the world grid: ring area (units^2), line length (units), 0 for a point.
pub(crate) fn part_size(part: &WholePart) -> f64 {
    match part.role {
        PartRole::Outer | PartRole::Inner => signed_area2(&part.xy).unsigned_abs() as f64 / 2.0,
        PartRole::Line => part
            .xy
            .windows(2)
            .map(|w| {
                let dx = w[1].x as f64 - w[0].x as f64;
                let dy = f64::from(w[1].y) - f64::from(w[0].y);
                dx.hypot(dy)
            })
            .sum(),
        PartRole::Point => 0.0,
    }
}

fn facts(parts: &[WholePart]) -> Facts {
    let area: f64 = parts
        .iter()
        .map(|p| match p.role {
            PartRole::Outer => ring_area_m2(&p.xy),
            PartRole::Inner => -ring_area_m2(&p.xy),
            PartRole::Line | PartRole::Point => 0.0,
        })
        .sum();
    Facts {
        area_m2: area.max(0.0),
        length_m: 0.0,
        tiebreak: tiebreak(parts[0].xy[0]),
    }
}

// Geodesic area of a ring by spherical excess, summed over the edge-to-equator trapezoids.
fn ring_area_m2(xy: &[WorldXY]) -> f64 {
    let ll: Vec<(f64, f64)> = xy
        .iter()
        .map(|p| {
            let (lon, lat) = unproject(*p);
            (lon.to_radians(), (lat.to_radians() / 2.0).tan())
        })
        .collect();
    let n = ll.len();
    let excess: f64 = (0..n)
        .map(|i| {
            let (l1, t1) = ll[i];
            let (l2, t2) = ll[(i + 1) % n];
            let mut d = l2 - l1;
            if d > std::f64::consts::PI {
                d -= std::f64::consts::TAU;
            } else if d < -std::f64::consts::PI {
                d += std::f64::consts::TAU;
            }
            2.0 * ((d / 2.0).tan() * (t1 + t2)).atan2(1.0 + t1 * t2)
        })
        .sum();
    excess.abs() * EARTH_RADIUS_M * EARTH_RADIUS_M
}

// Vertex keep-zooms (junctions in `marks` as anchors, ring rule without) and part keeps.
pub(crate) fn keep_feature(wf: &mut WholeFeature, marks: &[JunctionMark], limits: &Limits) {
    let mut anchors = Vec::new();
    for (p, part) in wf.parts.iter_mut().enumerate() {
        anchors.clear();
        anchors.extend(
            marks
                .iter()
                .filter(|m| m.part as usize == p)
                .map(|m| m.index),
        );
        let closed = matches!(part.role, PartRole::Outer | PartRole::Inner);
        part.vertex_keep.clear();
        dp_keep(
            &part.xy,
            closed,
            &anchors,
            limits.finest_tolerance_px,
            &mut part.vertex_keep,
        );
        part.keep = Some(match part.role {
            PartRole::Outer | PartRole::Inner => {
                KeepZoom::from_area(part_size(part), limits.size_floor_px)
            }
            PartRole::Line => KeepZoom::from_length(part_size(part), limits.size_floor_px),
            PartRole::Point => KeepZoom(0),
        });
    }
}

// One feature cut into z13 pieces, its interior nodes and its row.
pub(crate) struct Cut {
    pieces: Vec<PieceRec>,
    interiors: Vec<InteriorRec>,
    feature: FeatureRec,
    counters: Counters,
}

// Drops vertices never kept at max_zoom (numbered before), cuts every part with staircases, finds interiors.
pub(crate) fn cut_feature(
    wf: WholeFeature,
    ds: u8,
    class: ClassCode,
    max_zoom: u8,
    sink: &mut PieceSink,
) -> Cut {
    let threshold = KeepZoom::threshold(max_zoom, 1.0);
    let tiebreak = wf.facts.tiebreak;
    let mut out = Cut {
        pieces: Vec::new(),
        interiors: Vec::new(),
        feature: FeatureRec {
            ds,
            tiebreak,
            id: wf.id,
            source_part: wf.source_part,
            class,
            area_m2: wf.facts.area_m2,
            length_m: wf.facts.length_m,
            parts: Vec::with_capacity(wf.parts.len()),
            ranges: Vec::new(),
            attrs: wf.attrs,
        },
        counters: Counters::new(),
    };
    let mut polygon = Polygon::default();
    let (mut xy, mut index, mut keep) = (Vec::new(), Vec::new(), Vec::new());
    for (p, part) in wf.parts.iter().enumerate() {
        let p = p as u32;
        xy.clear();
        index.clear();
        keep.clear();
        for (i, (v, k)) in part.xy.iter().zip(&part.vertex_keep).enumerate() {
            if k.present(threshold) {
                xy.push(*v);
                index.push(i as u32);
                keep.push(*k);
            }
        }
        bump(
            &mut out.counters,
            "vertices.never_kept",
            (part.xy.len() - xy.len()) as u64,
        );
        let closed = matches!(part.role, PartRole::Outer | PartRole::Inner);
        sink.clear();
        cut(
            &PartGeom {
                xy: &xy,
                index: &index,
                closed,
            },
            &keep,
            BASE_LEVEL,
            sink,
        );
        if sink.pieces.len() > 1 {
            bump(&mut out.counters, "pieces.cut", sink.pieces.len() as u64);
        }
        for piece in &sink.pieces {
            let r = piece.xy.start as usize..piece.xy.end as usize;
            bump(
                &mut out.counters,
                "staircase.entries",
                u64::from(piece.left) + u64::from(piece.right),
            );
            out.pieces.push(PieceRec {
                ds,
                level: piece.node.z,
                hilbert: piece.node.hilbert(),
                class,
                tiebreak,
                id: wf.id,
                source_part: wf.source_part,
                part: p,
                offset: piece.offset,
                left: piece.left,
                right: piece.right,
                xy: sink.xy[r.clone()].to_vec(),
                keep: sink.keep[r].to_vec(),
                index: Vec::new(),
            });
        }
        if part.role == PartRole::Outer {
            polygon.flush(&mut out, ds, tiebreak, (wf.id, wf.source_part));
            polygon.part = p;
        }
        if closed {
            polygon.push(&xy);
        }
        out.feature.parts.push(PartRow {
            keep: part.keep.unwrap_or(KeepZoom::NEVER),
            role: part.role,
            polygon: part.polygon,
            size: part_size(part),
        });
    }
    polygon.flush(&mut out, ds, tiebreak, (wf.id, wf.source_part));
    out
}

// The stored rings of one polygon, collected for its interior nodes.
#[derive(Default)]
struct Polygon {
    part: u32,
    xy: Vec<WorldXY>,
    rings: Vec<Range<u32>>,
    nodes: Vec<Node>,
}

impl Polygon {
    fn push(&mut self, ring: &[WorldXY]) {
        let start = self.xy.len() as u32;
        self.xy.extend_from_slice(ring);
        self.rings.push(start..self.xy.len() as u32);
    }

    fn flush(&mut self, out: &mut Cut, ds: u8, tiebreak: u64, (id, source_part): (GersId, u32)) {
        if self.rings.is_empty() {
            return;
        }
        self.nodes.clear();
        interior_nodes(
            &PolygonGeom {
                xy: &self.xy,
                rings: &self.rings,
            },
            BASE_LEVEL,
            &mut self.nodes,
        );
        bump(&mut out.counters, "interior.nodes", self.nodes.len() as u64);
        out.interiors.extend(self.nodes.iter().map(|n| InteriorRec {
            ds,
            level: n.z,
            hilbert: n.hilbert(),
            tiebreak,
            id,
            source_part,
            part: self.part,
        }));
        self.xy.clear();
        self.rings.clear();
    }
}

// The piece, interior and feature runs of one pass.
pub(crate) struct StoreSorters {
    pieces: Sorter<PieceRec>,
    interiors: Sorter<InteriorRec>,
    features: Sorter<FeatureRec>,
    counters: Counters,
}

impl StoreSorters {
    pub fn new(work: &Path, budget: u64) -> StoreSorters {
        StoreSorters {
            pieces: Sorter::new(work, budget),
            interiors: Sorter::new(work, budget),
            features: Sorter::new(work, budget),
            counters: Counters::new(),
        }
    }

    pub fn push(&mut self, cut: Cut) -> Result<()> {
        cut.counters
            .into_iter()
            .for_each(|(k, n)| bump(&mut self.counters, k, n));
        cut.pieces
            .into_iter()
            .try_for_each(|p| self.pieces.push(p))?;
        cut.interiors
            .into_iter()
            .try_for_each(|i| self.interiors.push(i))?;
        self.features.push(cut.feature)
    }

    pub fn finish(self, ctx: &IngestCtx, pass: Pass, counters: &mut Counters) -> Result<()> {
        self.pieces.finish(&ctx.work_file(WorkFile::Pieces(pass)))?;
        self.interiors
            .finish(&ctx.work_file(WorkFile::Interiors(pass)))?;
        self.features
            .finish(&ctx.work_file(WorkFile::Features(pass)))?;
        self.counters
            .into_iter()
            .for_each(|(k, n)| bump(counters, k, n));
        Ok(())
    }
}

// Whole features of shared datasets for one unit: segments and rings point at `whole` by local index.
pub(crate) struct SharedOut {
    whole: Vec<(u8, WholeFeature)>,
    segments: Vec<SegmentRec>,
    rings: Vec<RingRec>,
}

struct WholeRun {
    whole: RunWriter<WholeFeature>,
    rings: RunWriter<RingRec>,
    rows: u64,
}

// The whole-feature runs (row order), ring sizes and segment sort of the shared datasets.
pub(crate) struct WholeSink {
    runs: BTreeMap<u8, WholeRun>,
    segments: Sorter<SegmentRec>,
    segments_path: std::path::PathBuf,
}

impl WholeSink {
    pub fn new(dir: &Path, datasets: &[(u8, DatasetId)], budget: u64) -> Result<WholeSink> {
        let mut runs = BTreeMap::new();
        for &(code, ds) in datasets {
            let run = WholeRun {
                whole: RunWriter::create(&dir.join(WorkFile::Whole(ds).name()))?,
                rings: RunWriter::create(&dir.join(rings_file(ds)))?,
                rows: 0,
            };
            runs.insert(code, run);
        }
        Ok(WholeSink {
            runs,
            segments: Sorter::new(dir, budget),
            segments_path: dir.join(WorkFile::Segments.name()),
        })
    }

    // Splits whole features by dataset code (None: not kept); with segments and ring sizes when asked.
    pub fn split(
        whole: Vec<WholeFeature>,
        code: impl Fn(DatasetId) -> Option<u8>,
        with_segments: bool,
    ) -> SharedOut {
        let mut out = SharedOut {
            whole: Vec::with_capacity(whole.len()),
            segments: Vec::new(),
            rings: Vec::new(),
        };
        for wf in whole {
            let Some(ds) = code(wf.ds) else { continue };
            let feature = out.whole.len() as u64;
            for (p, part) in wf.parts.iter().enumerate().filter(|_| with_segments) {
                let n = part.xy.len();
                out.rings.push(RingRec {
                    ds,
                    feature,
                    part: p as u32,
                    n: n as u32,
                });
                out.segments.extend((0..n).map(|i| {
                    let (u, v) = (part.xy[i].wrapped(), part.xy[(i + 1) % n].wrapped());
                    SegmentRec {
                        ds,
                        a: u.min(v),
                        b: u.max(v),
                        id: wf.id,
                        feature,
                        part: p as u32,
                        index: i as u32,
                    }
                }));
            }
            out.whole.push((ds, wf));
        }
        out
    }

    pub fn push(&mut self, out: SharedOut) -> Result<()> {
        let mut rows = Vec::with_capacity(out.whole.len());
        for (code, wf) in &out.whole {
            let run = self.runs.get_mut(code).ok_or_else(|| {
                IngestError::Source(format!("dataset code {code} has no whole run"))
            })?;
            rows.push(run.rows);
            run.rows += 1;
            run.whole.push(wf)?;
        }
        for mut ring in out.rings {
            ring.feature = rows[ring.feature as usize];
            if let Some(run) = self.runs.get_mut(&ring.ds) {
                run.rings.push(&ring)?;
            }
        }
        for mut seg in out.segments {
            seg.feature = rows[seg.feature as usize];
            self.segments.push(seg)?;
        }
        Ok(())
    }

    pub fn finish(self) -> Result<()> {
        for run in self.runs.into_values() {
            run.whole.finish()?;
            run.rings.finish()?;
        }
        self.segments.finish(&self.segments_path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Facts;

    fn ring(id: u128, xy: &[(u64, u32)]) -> WholeFeature {
        WholeFeature {
            ds: DatasetId {
                ty: OvertureType::Water,
                kind: GeomKind::Polygon,
            },
            id: GersId(id),
            source_part: 0,
            class: ClassKey {
                subtype: None,
                class: None,
            },
            attrs: Vec::new(),
            ranges: Vec::new(),
            facts: Facts {
                area_m2: 0.0,
                length_m: 0.0,
                tiebreak: 0,
            },
            parts: vec![WholePart {
                role: PartRole::Outer,
                polygon: 0,
                xy: xy.iter().map(|&(x, y)| WorldXY { x, y }).collect(),
                keep: None,
                vertex_keep: Vec::new(),
            }],
        }
    }

    // Shared borders across the 180° line must still be found.
    #[test]
    fn an_east_edge_segment_equals_its_west_edge_twin() {
        const EAST: u64 = 1 << 32;
        let east = ring(1, &[(EAST - 160, 1600), (EAST, 1600), (EAST, 3200)]);
        let west = ring(2, &[(0, 3200), (0, 1600), (160, 3200)]);
        let segments = |wf| WholeSink::split(vec![wf], |_| Some(0), true).segments;
        let (east, west) = (segments(east), segments(west));
        let (e, w) = (east[1], west[0]);
        assert_eq!((e.a.x, e.b.x), (0, 0));
        assert_eq!((e.ds, e.a, e.b), (w.ds, w.a, w.b));
        assert_ne!(e.id, w.id);
    }
}
