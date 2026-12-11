use std::collections::HashMap;
use std::ops::Range;

use kiln_core::{
    BASE_LEVEL, Counter, Counts, Frame, GRID_SHIFT, GridRect, GridXY, KeepZoom, Node, WorldRect,
};
use kiln_expr::{Frame as ExprFrame, Saved};
use kiln_geom::{
    CellScratch, Chains, ClipScratch, ClusterScratch, RingGroups, Rings, ShapeError, SmoothScratch,
    Status, TileGrid, TileSquare, UnionScratch, ValidScratch, clip_close, clusters, feature_valid,
    reduce_ring, shape_triangles, smooth, snap, union, winding_step,
};
use kiln_profile::Raised;
use kiln_store::{BLOCK, CellView, PartRole, PieceRow};
use tessera::{ShapeLayer, VolumeCorner, VolumeLayer};

use crate::BakeError;
use crate::attrs::Columns;
use crate::chain::{PartScratch, PieceRef, TilePart, tile_part};
use crate::clock::{Clock, Phase};
use crate::labels::LabelScratch;
use crate::line::LineScratch;
use crate::order::layer_order;
use crate::paths::PathScratch;
use crate::row::StoreRow;
use crate::rule::{Cut, EXTENT, LayerOut, Rule, ShardRule};
use crate::seams::OnEdge;
use crate::task::RaisedStats;
use crate::volume::{
    Heights, Kept, VolumeFeature, VolumeRow, VolumeScratch, YieldScratch, border_spans, remainder,
    volume,
};
use crate::window::{CELL_SHIFT, CELLS, CellBox, DatasetWindow, WinCell, Window};

const WORLD: i64 = 1 << 32;
pub(crate) const TILE_GRID: GridRect = GridRect {
    min_x: 0,
    min_y: 0,
    max_x: EXTENT as i32,
    max_y: EXTENT as i32,
};
const CELL_STEPS: u32 = CELL_SHIFT - GRID_SHIFT;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Unit {
    Empty,
    // Geometry is exactly the tile square.
    Fill,
    Data,
}

// One output feature of a unit, index-parallel with the unit's `Rings` features.
#[derive(Clone, Copy, Debug)]
pub(crate) struct OutFeat {
    pub tiebreak: u64,
    pub id: u128,
    // The point's part within its feature; 0 for everything else.
    pub part: u32,
    // The feature's class program in `Rule::programs`, and its lets kept by `select`, or NONE.
    pub prog: u32,
    pub saved: u32,
    pub src: u8,
    pub shard: u16,
    pub row: u32,
}

// One thread's buffers for `unit`; nothing in them outlives a unit but capacity.
#[derive(Default)]
pub(crate) struct UnitScratch {
    out: Rings,
    pub(crate) feats: Vec<OutFeat>,
    gather: Vec<Gathered>,
    skipped: Vec<(u8, u16, u32)>,
    pub(crate) hits: Vec<u32>,
    kept: Chains,
    pins: Vec<bool>,
    part: PartScratch,
    smooth: SmoothScratch,
    clip: ClipScratch,
    valid: ValidScratch,
    groups: RingGroups,
    unioned: Rings,
    status: Vec<Status>,
    union: UnionScratch,
    rank: Vec<u32>,
    by_row: Vec<u32>,
    pending: Vec<Pending>,
    alone: Vec<u32>,
    boxes: Vec<[i32; 4]>,
    sweep: Vec<u32>,
    touched: Vec<bool>,
    shown: Vec<bool>,
    to_union: Vec<u32>,
    touch: Vec<u32>,
    touch_at: Vec<u32>,
    cluster: ClusterScratch,
    cluster_of: Vec<u32>,
    member_valid: Vec<bool>,
    unite: Vec<(u32, u32, bool)>,
    retry: RingGroups,
    retried: Rings,
    retry_status: Vec<Status>,
    pub(crate) cols: Columns,
    pub(crate) order: Vec<u32>,
    cells: CellScratch,
    triangles: Vec<GridXY>,
    corners: HashMap<u64, u32>,
    // Point units: one position per feature in `feats`, in frame grid steps.
    pub(crate) points: Vec<GridXY>,
    pub(crate) line: LineScratch,
    pub(crate) label: LabelScratch,
    pub(crate) paths: PathScratch,
    pub(crate) clock: Clock,
    pub(crate) frame: ExprFrame,
    // The lets the gates of this unit's features computed.
    pub(crate) saved: Saved,
    edge_found: Vec<Found>,
    edge_feat: Vec<(u32, u8, u16, u16, bool)>,
    edge_cols: Columns,
    pub(crate) on_edge: Vec<OnEdge>,
    walls: Vec<(u32, u8, u16, u16)>,
    ids: Vec<(u8, u128, u32)>,
    beyond: Chains,
    volume: VolumeScratch,
    rows: Vec<VolumeRow>,
    ground: Vec<(u32, [i32; 4])>,
    borders: Vec<Border>,
    spans: Vec<Kept>,
    over: Vec<u32>,
    yielding: YieldScratch,
    pub(crate) raised: RaisedStats,
}

impl UnitScratch {
    // The attribute and sort columns of `feats`, each evaluated over its feature row.
    pub(crate) fn fill(&mut self, rule: &Rule<'_>, counts: &mut Counts) {
        let feats = &self.feats;
        self.cols.fill(
            rule,
            &mut self.frame,
            &self.saved,
            counts,
            feats.len(),
            |i| {
                let f = &feats[i];
                store_row(rule, f.src, f.shard, f.row, f.prog, f.saved)
            },
        );
    }

    fn edge_classes(&mut self, rule: &Rule<'_>, layer: &LayerOut) {
        let found = &self.edge_found;
        self.edge_cols.fill(
            rule,
            &mut self.frame,
            &self.saved,
            &mut Counts::default(),
            found.len(),
            |i| {
                let f = &found[i];
                store_row(rule, f.src, f.shard, f.row, f.prog, f.saved)
            },
        );
        for &(f, side, lo, hi, inward) in &self.edge_feat {
            let Some(class) = class_of(layer, &self.edge_cols, f) else {
                continue;
            };
            let (key, role) = match rule.raised {
                Some(Raised::Volumes) => {
                    let h = heights(&self.edge_cols, f, class, &mut 0);
                    if h.base >= h.top {
                        continue;
                    }
                    let role = if yields(&self.edge_cols, f, rule.yields) {
                        Role::Yields
                    } else if rule.yields.is_some() && h.base == 0 {
                        Role::Grounded
                    } else {
                        Role::Other
                    };
                    (seam_key(h), role)
                }
                _ => (class as u64, Role::Other),
            };
            self.borders.push(Border {
                side,
                lo,
                hi,
                inward,
                key,
                role,
            });
        }
        border_records(rule.layer, &self.borders, &mut self.on_edge);
    }
}

#[derive(Clone, Copy, Debug)]
struct Border {
    side: u8,
    lo: u16,
    hi: u16,
    inward: bool,
    key: u64,
    role: Role,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Other,
    Grounded,
    Yields,
}

// Each stretch's own record; a yielding volume's are left to `raise`, which knows what its cut keeps.
fn border_records(layer: u16, borders: &[Border], on_edge: &mut Vec<OnEdge>) {
    on_edge.extend(
        borders
            .iter()
            .filter(|b| b.role != Role::Yields)
            .map(|b| OnEdge {
                side: b.side,
                layer,
                key: b.key,
                lo: b.lo,
                hi: b.hi,
                inward: b.inward,
            }),
    );
}

fn unkept(kept: &[Kept], side: u8, lo: u16, hi: u16, mut each: impl FnMut(u16, u16)) {
    let mut from = lo;
    for &(_, l, r) in kept.iter().filter(|k| k.0 == side && k.2 > lo && k.1 < hi) {
        if l > from {
            each(from, l);
        }
        from = from.max(r);
    }
    if from < hi {
        each(from, hi);
    }
}

fn seam_key(h: Heights) -> u64 {
    VolumeCorner {
        class: h.class,
        base: h.base,
        top: h.top,
        ..VolumeCorner::default()
    }
    .seam_key()
}

fn store_row<'r, 's>(
    rule: &'r Rule<'s>,
    src: u8,
    shard: u16,
    row: u32,
    prog: u32,
    saved: u32,
) -> (u32, u32, StoreRow<'r, 's>) {
    let shard = &rule.sources[usize::from(src)].shards[usize::from(shard)];
    let feature = shard.view.feature(row);
    let row = StoreRow::new(
        &shard.columns,
        row,
        feature.fact,
        feature.tiebreak,
        Some(feature.id().0),
        rule.altitudes.as_deref(),
    );
    (prog, saved, row)
}

#[derive(Clone, Copy)]
struct Found {
    src: u8,
    shard: u16,
    row: u32,
    prog: u32,
    saved: u32,
}

struct ScanCell<'a, 's> {
    src: u8,
    shard: &'a ShardRule<'s>,
    wc: &'a WinCell<'s>,
    probe: Probe,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Gathered {
    src: u8,
    shard: u16,
    row: u32,
    interior: bool,
    part: u32,
    offset: u32,
    inside: bool,
    hilbert: u64,
    at: u32,
    piece: u32,
}

pub(crate) fn read_region(rule: &Rule<'_>, rect: WorldRect) -> WorldRect {
    let r = grow(rect, rule.margin);
    WorldRect {
        min_y: r.min_y.max(0),
        max_y: r.max_y.min(WORLD),
        ..r
    }
}

// A unit's frame: the tile's north-west corner.
pub(crate) fn tile_frame(tile: Node) -> Frame {
    let r = tile.rect();
    Frame {
        x: r.min_x,
        y: r.min_y,
    }
}

pub(crate) fn grow(r: WorldRect, by: i64) -> WorldRect {
    WorldRect {
        min_x: r.min_x - by,
        min_y: r.min_y - by,
        max_x: r.max_x + by,
        max_y: r.max_y + by,
    }
}

struct At<'a> {
    frame: Frame,
    square: GridRect,
    edge: TileSquare,
    region: WorldRect,
    grid: TileGrid,
    cell: (i64, u32),
    cell_corner: GridXY,
    deep: bool,
    tile: Node,
    layer: &'a str,
}

impl At<'_> {
    fn union_failed(&self) -> BakeError {
        BakeError::Union {
            tile: self.tile,
            layer: self.layer.to_owned(),
        }
    }

    #[inline]
    fn misses(&self, b: [u32; 4], (ox, oy): (i64, i64)) -> bool {
        let sq = self.square;
        i64::from(b[2]) + ox < i64::from(sq.min_x)
            || i64::from(b[0]) + ox > i64::from(sq.max_x)
            || i64::from(b[3]) + oy < i64::from(sq.min_y)
            || i64::from(b[1]) + oy > i64::from(sq.max_y)
    }
}

// 2 grid steps per unit from the cell centre: `meets` is conservative, `inside` exact.
pub(crate) struct Probe {
    // A box meets the square when its max x, min x, max y, min y are >=, <=, >=, <= these.
    meet: [i16; 4],
    inside: [i32; 4],
    // Added to a stored position of the cell, it is in frame grid steps.
    pub(crate) ox: i64,
    pub(crate) oy: i64,
    rect: GridRect,
}

impl Probe {
    fn new(at: &At<'_>, x: i64, y: u32) -> Probe {
        Probe::at(at.frame, at.square, x, y)
    }

    // Cell (x, y) against `square` in the grid steps of `frame`.
    pub(crate) fn at(frame: Frame, square: GridRect, x: i64, y: u32) -> Probe {
        let (ox, oy) = cell_offset(frame, x);
        let gx = (x.rem_euclid(CELLS) << CELL_STEPS) + ox;
        let gy = (i64::from(y) << CELL_STEPS) + oy;
        let half = 1i64 << (CELL_STEPS - 1);
        let (cx, cy) = (gx + half, gy + half);
        let sq = square;
        let lo = |s: i32, c: i64| (i64::from(s) - c).div_euclid(2);
        let hi = |s: i32, c: i64| (i64::from(s) - c + 1).div_euclid(2);
        let (min, max) = (i64::from(i16::MIN), i64::from(i16::MAX));
        let b = [
            lo(sq.min_x, cx),
            hi(sq.max_x, cx),
            lo(sq.min_y, cy),
            hi(sq.max_y, cy),
        ];
        let meet = [b[0] + 1, b[1] - 1, b[2] + 1, b[3] - 1].map(|v| v.clamp(min, max) as i16);
        let inside = b.map(|v| v.clamp(min, max) as i32);
        let size = 1i64 << CELL_STEPS;
        Probe {
            meet,
            inside,
            ox,
            oy,
            rect: GridRect {
                min_x: gx as i32,
                min_y: gy as i32,
                max_x: (gx + size) as i32,
                max_y: (gy + size) as i32,
            },
        }
    }

    // For lines: a box touching a min edge of the square meets it (a stretch along a min edge is inside, `clip_lines`).
    pub(crate) fn with_min_edges(mut self) -> Probe {
        self.meet[0] = self.meet[0].saturating_sub(1);
        self.meet[2] = self.meet[2].saturating_sub(1);
        self
    }

    // The piece box shares area with the open square, or may.
    #[inline]
    pub(crate) fn meets(&self, b: [i16; 4]) -> bool {
        let m = &self.meet;
        (b[2] >= m[0]) & (b[0] <= m[1]) & (b[3] >= m[2]) & (b[1] <= m[3])
    }

    #[inline]
    fn mask(&self, bbox: &[[i16; 4]], keep: &[KeepZoom], t: KeepZoom) -> u64 {
        bbox.iter()
            .zip(keep)
            .enumerate()
            .fold(0, |m, (i, (&b, &k))| {
                m | u64::from(k.present(t) & self.meets(b)) << i
            })
    }

    #[inline]
    fn inside(&self, b: [i16; 4]) -> bool {
        let m = &self.inside;
        i32::from(b[0]) > m[0]
            && i32::from(b[2]) < m[1]
            && i32::from(b[1]) > m[2]
            && i32::from(b[3]) < m[3]
    }

    pub(crate) fn piece<'s>(&self, cell: &CellView<'s>, k: usize) -> PieceRef<'s> {
        let v = cell.vertices(k);
        let p = &cell.pieces[k];
        PieceRef {
            xy: &cell.xy[v.clone()],
            keep: &cell.keep[v.clone()],
            along: cell.along.get(v).unwrap_or(&[]),
            left: usize::from(p.left),
            right: usize::from(p.right),
            offset: p.offset,
            ox: self.ox,
            oy: self.oy,
        }
    }
}

// Added to a stored position of a cell in unwrapped column x, it is in the grid steps of `frame`.
#[inline]
pub(crate) fn cell_offset(frame: Frame, x: i64) -> (i64, i64) {
    copy_offset(frame, x.div_euclid(CELLS))
}

#[inline]
fn copy_offset(frame: Frame, copy: i64) -> (i64, i64) {
    (
        (copy << (32 - GRID_SHIFT)) - (frame.x >> GRID_SHIFT),
        -(frame.y >> GRID_SHIFT),
    )
}

pub(crate) fn unit(
    rule: &Rule<'_>,
    layer: &LayerOut,
    tile: Node,
    window: &Window<'_>,
    s: &mut UnitScratch,
    counts: &mut Counts,
    shapes: &mut tessera::Tile,
) -> Result<Unit, BakeError> {
    let r = tile.rect();
    let region = read_region(rule, r);
    let frame = Frame {
        x: r.min_x,
        y: r.min_y,
    };
    let b = CellBox::of(region);
    let square = frame.rect(r);
    let home = CellBox::of(r);
    let mut at = At {
        frame,
        square,
        edge: TileSquare::new(square),
        region,
        grid: TileGrid::new(tile, frame, EXTENT),
        cell: (home.x0, home.y0),
        cell_corner: GridXY::default(),
        deep: tile.z > BASE_LEVEL,
        tile,
        layer: &layer.name,
    };
    let corner = Probe::new(&at, home.x0, home.y0).rect;
    at.cell_corner = GridXY {
        x: corner.min_x,
        y: corner.min_y,
    };
    s.out.clear();
    s.feats.clear();
    s.saved.clear();
    s.edge_found.clear();
    s.edge_feat.clear();
    s.walls.clear();
    s.borders.clear();
    s.gather.clear();
    s.skipped.clear();
    for (si, src) in rule.sources.iter().enumerate() {
        let Some(dw) = window.dataset(src.ds) else {
            continue;
        };
        for y in b.y0..=b.y1 {
            for (wi, wc) in dw.row(y, b.x0, b.x1) {
                scan_cell(rule, si, wi, wc, &at, s, counts)?;
            }
        }
        gather_interiors(rule, si, dw, &at, &mut s.gather, &mut s.skipped);
    }
    s.skipped.sort_unstable();
    s.skipped.dedup();
    counts[Counter::PathSkippedFeatures] += s.skipped.len() as u64;
    if !s.gather.is_empty() {
        s.clock.to(Phase::Polygons);
        general(rule, window, &at, s, counts)?;
    }
    if !s.edge_found.is_empty() {
        s.clock.to(Phase::Attributes);
        s.edge_classes(rule, layer);
    }
    if s.feats.is_empty() {
        return Ok(Unit::Empty);
    }
    s.clock.to(Phase::Attributes);
    s.fill(rule, counts);
    s.clock.to(Phase::Order);
    layer_order(&s.feats, &mut s.order);
    if rule.raised.is_some() {
        s.clock.to(Phase::Polygons);
        walls_beyond(rule, window, &at, s);
        s.clock.to(Phase::Shapes);
        let out = volumes(rule, layer, &at, s, counts)?;
        if out.indices.is_empty() {
            return Ok(Unit::Empty);
        }
        shapes.layers.push(tessera::Layer::Volumes(out));
        return Ok(Unit::Data);
    }
    let corners = square_corners(&at);
    if rule.merge {
        s.clock.to(Phase::Merge);
        merge(rule, &corners, &at, s, counts)?;
        if s.order.is_empty() {
            return Ok(Unit::Empty);
        }
    }
    s.clock.to(Phase::Shapes);
    let fill = matches!(s.order[..], [f] if is_square(&s.out, f as usize, &corners));
    let out = triangles(rule.layer, layer, &at, s, counts)?;
    if out.indices.is_empty() {
        return Ok(Unit::Empty);
    }
    counts[Counter::FeaturesOut] += s.order.len() as u64;
    counts[Counter::VerticesOut] += vertices(&s.out, &s.order);
    counts[Counter::TrianglesOut] += (out.indices.len() / 3) as u64;
    shapes.layers.push(tessera::Layer::Shapes(out));
    Ok(if fill { Unit::Fill } else { Unit::Data })
}

fn volumes(
    rule: &Rule<'_>,
    layer: &LayerOut,
    at: &At<'_>,
    s: &mut UnitScratch,
    counts: &mut Counts,
) -> Result<VolumeLayer, BakeError> {
    let UnitScratch {
        feats,
        order,
        cols,
        rows,
        raised,
        ..
    } = &mut *s;
    order.sort_unstable_by_key(|&f| {
        let o = &feats[f as usize];
        (o.id, o.src, o.shard, o.row)
    });
    rows.clear();
    for &f in order.iter() {
        let Some(class) = class_of(layer, cols, f) else {
            return Err(BakeError::Class {
                tile: at.tile,
                layer: layer.name.clone(),
                class: cols
                    .text(0, f)
                    .map(|v| String::from_utf8_lossy(v).into_owned()),
            });
        };
        let h = heights(cols, f, class, &mut raised.clamped);
        if h.base >= h.top {
            raised.dropped += 1;
            continue;
        }
        rows.push(VolumeRow {
            f,
            h,
            yields: yields(cols, f, rule.yields),
        });
    }
    raise(rule.layer, rule.check_union, rule.weld, s, counts).ok_or_else(|| at.union_failed())
}

// The volumes of `rows` in order, each that yields less the grounded volumes it meets; None when a union fails.
fn raise(
    layer: u16,
    check: bool,
    weld: i64,
    s: &mut UnitScratch,
    counts: &mut Counts,
) -> Option<VolumeLayer> {
    let UnitScratch {
        out,
        walls,
        rows,
        ground,
        borders,
        spans,
        over,
        yielding,
        on_edge,
        clock,
        volume: scratch,
        raised,
        ..
    } = s;
    walls.sort_unstable();
    ground.clear();
    if rows.iter().any(|r| r.yields) {
        let grounded = rows.iter().filter(|r| !r.yields && r.h.base == 0);
        ground.extend(grounded.map(|r| (r.f, bounds(out, r.f as usize))));
    }
    let grounded = borders.iter().filter(|b| b.role == Role::Grounded);
    let mut volumes = VolumeLayer {
        layer,
        ..VolumeLayer::default()
    };
    let mut kept = Vec::new();
    for &VolumeRow { f, h, yields } in rows.iter() {
        let from = walls.partition_point(|w| w.0 < f);
        let to = walls.partition_point(|w| w.0 <= f);
        kept.clear();
        kept.extend(walls[from..to].iter().map(|w| (w.1, w.2, w.3)));
        let (mut rings, mut g) = (&*out, f as usize);
        if yields {
            let record = |side, lo, hi, inward| OnEdge {
                side,
                layer,
                key: seam_key(h),
                lo,
                hi,
                inward,
            };
            let own = kept.len();
            border_spans(out, g, spans);
            for c in grounded.clone() {
                for &(_, a, b) in spans.iter().filter(|e| e.0 == c.side) {
                    let (lo, hi) = (c.lo.max(a), c.hi.min(b));
                    if lo >= hi {
                        continue;
                    }
                    if !c.inward {
                        kept.push((c.side, lo, hi));
                    }
                    unkept(&kept[..own], c.side, lo, hi, |lo, hi| {
                        on_edge.push(record(c.side, lo, hi, !c.inward));
                    });
                }
            }
            let b = bounds(out, g);
            over.clear();
            over.extend(
                ground
                    .iter()
                    .filter(|(_, c)| b[0] < c[2] && c[0] < b[2] && b[1] < c[3] && c[1] < b[3])
                    .map(|&(c, _)| c),
            );
            if !over.is_empty() {
                raised.yielded += 1;
                clock.to(Phase::Union);
                let cut = remainder(out, g, over, check, weld, yielding);
                clock.to(Phase::Shapes);
                match cut {
                    Status::Failed => return None,
                    Status::Empty => {
                        raised.covered += 1;
                        continue;
                    }
                    Status::Done | Status::Moved => {
                        (rings, g) = (&yielding.rest, 0);
                        border_spans(rings, g, spans);
                    }
                }
            }
            for &(side, l, r) in &kept[..own] {
                for &(_, a, b) in spans.iter().filter(|e| e.0 == side) {
                    let (lo, hi) = (l.max(a), r.min(b));
                    if lo < hi {
                        on_edge.push(record(side, lo, hi, true));
                    }
                }
            }
        }
        let (corners, triangles) = (volumes.corners.len(), volumes.indices.len());
        if !volume(
            VolumeFeature {
                rings,
                f: g,
                h,
                kept: &kept,
            },
            check,
            scratch,
            &mut volumes,
            raised,
        ) {
            return None;
        }
        counts[Counter::FeaturesOut] += 1;
        counts[Counter::VerticesOut] += (volumes.corners.len() - corners) as u64;
        counts[Counter::TrianglesOut] += ((volumes.indices.len() - triangles) / 3) as u64;
    }
    Some(volumes)
}

fn yields(cols: &Columns, f: u32, column: Option<usize>) -> bool {
    column.is_some_and(|c| cols.get(c, f) == Some(1))
}

// The rounded heights of a volume row: columns 1 and 2 hold its top and base in metres, null as 0.
fn heights(cols: &Columns, f: u32, class: usize, clamped: &mut u64) -> Heights {
    let per_m = f64::from((1.0 / tessera::HEIGHT_STEP_M).round());
    let mut step = |c: usize| {
        let v = (cols.get(c, f).map_or(0.0, f64::from_bits) * per_m).round();
        if !(0.0..=f64::from(u16::MAX)).contains(&v) {
            *clamped += 1;
        }
        if v.is_nan() {
            0
        } else {
            v.clamp(0.0, f64::from(u16::MAX)) as u16
        }
    };
    let top = step(1);
    let base = step(2);
    Heights {
        class: class as u16,
        base,
        top,
    }
}

fn class_of(layer: &LayerOut, cols: &Columns, f: u32) -> Option<usize> {
    let value = cols.text(0, f)?;
    layer.classes.iter().position(|c| c.as_bytes() == value)
}

pub(crate) fn cells_across(z: u8) -> u32 {
    if z >= 12 { 1 } else { 64 >> (z / 2) }
}

fn triangles(
    index: u16,
    layer: &LayerOut,
    at: &At<'_>,
    s: &mut UnitScratch,
    counts: &mut Counts,
) -> Result<ShapeLayer, BakeError> {
    let tile = at.tile;
    let UnitScratch {
        out,
        order,
        cols,
        cells,
        triangles,
        corners,
        ..
    } = s;
    let mut shapes = ShapeLayer {
        layer: index,
        ..ShapeLayer::default()
    };
    corners.clear();
    let across = cells_across(tile.z);
    for &f in order.iter() {
        let Some(class) = class_of(layer, cols, f) else {
            return Err(BakeError::Class {
                tile,
                layer: layer.name.clone(),
                class: cols
                    .text(0, f)
                    .map(|v| String::from_utf8_lossy(v).into_owned()),
            });
        };
        let class = class as u32;
        triangles.clear();
        let repaired = shape_triangles(out, f as usize, across, EXTENT as i32, cells, triangles)
            .map_err(|e| match e {
                ShapeError::Union => at.union_failed(),
                ShapeError::Area { covered, area } => BakeError::Triangles {
                    tile,
                    layer: layer.name.clone(),
                    covered,
                    area,
                },
            })?;
        counts[Counter::CellsRepaired] += u64::from(repaired);
        for q in triangles.iter() {
            let [x, y] = [q.x, q.y].map(|v| u16::try_from(v).unwrap_or(u16::MAX));
            let key = u64::from(x) | u64::from(y) << 16 | u64::from(class) << 32;
            let id = *corners.entry(key).or_insert_with(|| {
                shapes.corners.push([x, y]);
                shapes.classes.push(class);
                shapes.corners.len() as u32 - 1
            });
            shapes.indices.push(id);
        }
    }
    Ok(shapes)
}

const _: () = assert!(BLOCK <= 64);

fn scan_cell(
    rule: &Rule<'_>,
    si: usize,
    wi: usize,
    wc: &WinCell<'_>,
    at: &At<'_>,
    s: &mut UnitScratch,
    counts: &mut Counts,
) -> Result<(), BakeError> {
    let shard = &rule.sources[si].shards[usize::from(wc.shard)];
    let cell = &wc.view;
    let c = ScanCell {
        src: si as u8,
        shard,
        wc,
        probe: Probe::new(at, wc.x, wc.y),
    };
    let (mut start, mut block) = (0usize, 0usize);
    for run in cell.runs {
        let (first, ordinary, end) = (start, run.ordinary as usize, run.end as usize);
        let blocks = block..block + (ordinary - first).div_ceil(BLOCK);
        (start, block) = (end, blocks.end);
        let Some(cut) = rule.run_cut(shard, run.class) else {
            counts[Counter::DropClassRuns] += 1;
            continue;
        };
        let mut hits = std::mem::take(&mut s.hits);
        hits.clear();
        scan_blocks(
            cell,
            first..ordinary,
            blocks,
            &c.probe,
            cut.part_t,
            &mut hits,
            counts,
        );
        if !hits.is_empty() {
            s.clock.to(Phase::Polygons);
        }
        let mut done = first;
        for &h in &hits {
            let k = h as usize;
            if k < done {
                continue;
            }
            let row = cell.pieces[k].feature;
            let same = |p: &PieceRow| p.feature == row;
            let i = k - cell.pieces[first..k]
                .iter()
                .rev()
                .take_while(|p| same(p))
                .count();
            done = k
                + 1
                + cell.pieces[k + 1..ordinary]
                    .iter()
                    .take_while(|p| same(p))
                    .count();
            if let Err(e) = local_feature(rule, &c, i..done, cut, at, s, counts) {
                s.hits = hits;
                return Err(e);
            }
        }
        s.clock.to(Phase::Find);
        s.hits = hits;
        let mut next = ordinary;
        for run in cell.pieces[ordinary..end].chunk_by(|a, b| a.feature == b.feature) {
            let pieces = next..next + run.len();
            next = pieces.end;
            let row = run[0].feature;
            if shard
                .view
                .wide_box(row)
                .is_some_and(|b| at.misses(b, (c.probe.ox, c.probe.oy)))
            {
                s.skipped.push((si as u8, wc.shard, row));
                continue;
            }
            gather_pieces(&c, wi, pieces, &mut s.gather);
        }
    }
    Ok(())
}

fn gather_pieces(c: &ScanCell<'_, '_>, wi: usize, pieces: Range<usize>, out: &mut Vec<Gathered>) {
    let cell = &c.wc.view;
    for k in pieces {
        let p = &cell.pieces[k];
        let inside = cell.vertices(k).len() > usize::from(p.left) + usize::from(p.right);
        out.push(Gathered {
            src: c.src,
            shard: c.wc.shard,
            row: p.feature,
            interior: false,
            part: p.part,
            offset: p.offset,
            inside,
            hilbert: cell.hilbert,
            at: wi as u32,
            piece: k as u32,
        });
    }
}

// Cell piece indexes, block rows first, then the passing blocks' pieces.
#[inline(never)]
pub(crate) fn scan_blocks(
    cell: &CellView<'_>,
    pieces: Range<usize>,
    blocks: Range<usize>,
    probe: &Probe,
    t: KeepZoom,
    hits: &mut Vec<u32>,
    counts: &mut Counts,
) {
    let (bbox, keep) = (&cell.bbox[pieces.clone()], &cell.piece_keep[pieces.clone()]);
    let (block_bbox, block_keep) = (&cell.blocks[blocks.clone()], &cell.block_keep[blocks]);
    let (mut opened, mut tested) = (0, 0);
    for (w, (bb, bk)) in block_bbox.chunks(64).zip(block_keep.chunks(64)).enumerate() {
        let mut open = probe.mask(bb, bk, t);
        while open != 0 {
            let first = (w * 64 + open.trailing_zeros() as usize) * BLOCK;
            open &= open - 1;
            let r = first..(first + BLOCK).min(bbox.len());
            (opened, tested) = (opened + 1, tested + r.len());
            let mut hit = probe.mask(&bbox[r.clone()], &keep[r], t);
            while hit != 0 {
                hits.push((pieces.start + first + hit.trailing_zeros() as usize) as u32);
                hit &= hit - 1;
            }
        }
    }
    counts[Counter::BlocksTested] += block_bbox.len() as u64;
    counts[Counter::BlocksOpened] += opened;
    counts[Counter::PiecesTested] += tested as u64;
    counts[Counter::PiecesHit] += hits.len() as u64;
}

fn gather_interiors(
    rule: &Rule<'_>,
    si: usize,
    dw: &DatasetWindow<'_>,
    at: &At<'_>,
    out: &mut Vec<Gathered>,
    skipped: &mut Vec<(u8, u16, u32)>,
) {
    let b = CellBox::of(at.region);
    let shards = &rule.sources[si].shards;
    for (ii, w) in dw.interiors_in_rows(b.y0, b.y1) {
        let n = w.node.rect();
        let shift = w.copy * WORLD;
        let r = &at.region;
        if !(n.min_x + shift < r.max_x
            && r.min_x < n.max_x + shift
            && n.min_y < r.max_y
            && r.min_y < n.max_y)
        {
            continue;
        }
        if shards[usize::from(w.shard)]
            .view
            .wide_box(w.row.feature)
            .is_some_and(|b| at.misses(b, copy_offset(at.frame, w.copy)))
        {
            skipped.push((si as u8, w.shard, w.row.feature));
            continue;
        }
        out.push(Gathered {
            src: si as u8,
            shard: w.shard,
            row: w.row.feature,
            interior: true,
            part: w.row.part,
            offset: 0,
            inside: false,
            hilbert: 0,
            at: ii as u32,
            piece: 0,
        });
    }
}

fn local_feature(
    rule: &Rule<'_>,
    c: &ScanCell<'_, '_>,
    g: Range<usize>,
    cut: Cut,
    at: &At<'_>,
    s: &mut UnitScratch,
    counts: &mut Counts,
) -> Result<(), BakeError> {
    let (shard, probe) = (c.shard, &c.probe);
    let cell = &c.wc.view;
    let row = cell.pieces[g.start].feature;
    let Some((prog, saved)) = rule.select(shard, row, &mut s.frame, Some(&mut s.saved), counts)
    else {
        return Ok(());
    };
    let found = Found {
        src: c.src,
        shard: c.wc.shard,
        row,
        prog,
        saved,
    };
    let f = s.out.features.len();
    if g.len() == 1 && probe.inside(cell.bbox[g.start]) && rule.smooth.is_none() {
        match common(&probe.piece(cell, g.start), cut.vertex_t, at, &mut s.out) {
            Common::Ring => {
                counts[Counter::PathCommon] += 1;
                return finish(
                    rule,
                    Clipped {
                        found,
                        f,
                        snapped: true,
                        signed: false,
                    },
                    at,
                    s,
                    counts,
                );
            }
            Common::Collapsed => {
                counts[Counter::PathCommon] += 1;
                counts[Counter::DroppedEmptyAfterClip] += 1;
                return Ok(());
            }
            Common::Undecided => {}
        }
    }
    counts[Counter::PathGeneral] += 1;
    let UnitScratch {
        out,
        kept,
        pins,
        part,
        smooth: rounding,
        clip,
        ..
    } = s;
    kept.clear();
    pins.clear();
    part.on.clear();
    let (pinned, smoothing) = (rule.pins(usize::from(c.src)), rule.smooth.is_some());
    let present = |k: &usize| cell.piece_keep[*k].present(cut.part_t);
    let home = (c.wc.x, c.wc.y) == at.cell;
    let mut w = 0;
    for k in g.clone().filter(present) {
        if home {
            w += i32::from(cell.pieces[k].corner);
        }
        tile_part(
            TilePart {
                n: 1,
                piece: |_| probe.piece(cell, k),
                ring: true,
            },
            &at.edge,
            cut.vertex_t,
            part,
            kept,
            |forced, keep| {
                if smoothing {
                    pins.push(forced || (pinned && keep == KeepZoom::MIN));
                }
            },
        );
    }
    if at.deep {
        let segments = g
            .clone()
            .filter(present)
            .flat_map(|k| probe.piece(cell, k).segments(true));
        w = winding_step(w, at.cell_corner, GridXY::default(), segments);
    }
    if kept.chains.is_empty() && w <= 0 {
        keep_edges(at, found, None, s);
        return Ok(());
    }
    if let Some(sm) = rule.smooth {
        smooth(kept, Some(pins), sm.radius, sm.tol, rounding);
    }
    let signed = clip_close(kept, at.square, w, clip, out);
    if signed {
        counts[Counter::PathSlow] += 1;
    }
    let made = s.feats.len();
    finish(
        rule,
        Clipped {
            found,
            f,
            snapped: false,
            signed,
        },
        at,
        s,
        counts,
    )?;
    keep_edges(at, found, walled(rule, s, made), s);
    Ok(())
}

fn walled(rule: &Rule<'_>, s: &UnitScratch, before: usize) -> Option<u32> {
    (rule.raised.is_some() && s.feats.len() > before).then_some(before as u32)
}

fn keep_edges(at: &At<'_>, found: Found, walls: Option<u32>, s: &mut UnitScratch) {
    let f = s.edge_found.len() as u32;
    for &(bit, a, b, inward) in &s.part.on {
        let (p, q) = (at.grid.shape_point(a), at.grid.shape_point(b));
        let (u, v) = if bit & 3 != 0 { (p.y, q.y) } else { (p.x, q.x) };
        let (lo, hi) = (u.min(v) as u16, u.max(v) as u16);
        if lo < hi {
            s.edge_feat.push((f, bit, lo, hi, inward));
            if let Some(w) = walls.filter(|_| inward) {
                s.walls.push((w, bit, lo, hi));
            }
        }
    }
    if s.edge_feat.last().is_some_and(|e| e.0 == f) {
        s.edge_found.push(found);
    }
}

fn walls_beyond(rule: &Rule<'_>, window: &Window<'_>, at: &At<'_>, s: &mut UnitScratch) {
    let r = at.tile.rect();
    let size = 1i64 << CELL_SHIFT;
    let home = CellBox::of(r);
    let east = r.max_x.rem_euclid(size) == 0;
    let south = r.max_y % size == 0 && r.max_y < WORLD;
    if !east && !south {
        return;
    }
    s.ids.clear();
    s.ids.extend(
        s.feats
            .iter()
            .enumerate()
            .map(|(w, f)| (f.src, f.id, w as u32)),
    );
    s.ids.sort_unstable();
    let rows = (home.y0..=home.y1)
        .filter(|_| east)
        .map(|y| (y, home.x1 + 1, home.x1 + 1))
        .chain(south.then_some((home.y1 + 1, home.x0, home.x1)));
    for (y, x0, x1) in rows {
        for (si, src) in rule.sources.iter().enumerate() {
            let Some(dw) = window.dataset(src.ds) else {
                continue;
            };
            for (_, wc) in dw.row(y, x0, x1) {
                let shard = &src.shards[usize::from(wc.shard)];
                let (view, cell) = (&shard.view, &wc.view);
                let probe = Probe::new(at, wc.x, wc.y);
                let wide = cell.runs.iter().flat_map(|run| {
                    let (ordinary, end) = (run.ordinary as usize, run.end as usize);
                    cell.pieces[ordinary..end]
                        .chunk_by(|a, b| a.feature == b.feature)
                        .scan(ordinary, |at, g| {
                            *at += g.len();
                            Some(*at - g.len()..*at)
                        })
                });
                for pieces in wide {
                    let row = cell.pieces[pieces.start].feature;
                    if view
                        .wide_box(row)
                        .is_some_and(|b| at.misses(b, (probe.ox, probe.oy)))
                    {
                        continue;
                    }
                    let id = view.feature(row).id().0;
                    let from = s.ids.partition_point(|e| (e.0, e.1) < (si as u8, id));
                    let Some(&(.., w)) = s.ids.get(from).filter(|e| (e.0, e.1) == (si as u8, id))
                    else {
                        continue;
                    };
                    let cut = rule.cut(shard, row);
                    let (parts, part_keep) = (view.parts(row), view.part_keep(row));
                    let present = |p: u32| {
                        let polygon = parts[p as usize].polygon;
                        part_keep[p as usize].present(cut.part_t)
                            && (polygon == p || part_keep[polygon as usize].present(cut.part_t))
                    };
                    for j in pieces.filter(|&j| present(cell.pieces[j].part)) {
                        s.part.on.clear();
                        s.beyond.clear();
                        tile_part(
                            TilePart {
                                n: 1,
                                piece: |_| probe.piece(cell, j),
                                ring: false,
                            },
                            &at.edge,
                            cut.vertex_t,
                            &mut s.part,
                            &mut s.beyond,
                            |_, _| {},
                        );
                        for &(bit, a, b, _) in s.part.on.iter().filter(|e| e.3) {
                            let (p, q) = (at.grid.shape_point(a), at.grid.shape_point(b));
                            let (u, v) = if bit & 3 != 0 { (p.y, q.y) } else { (p.x, q.x) };
                            if u != v {
                                s.walls.push((w, bit, u.min(v) as u16, u.max(v) as u16));
                            }
                        }
                    }
                }
            }
        }
    }
}

enum Common {
    Ring,
    Collapsed,
    Undecided,
}

fn common(p: &PieceRef<'_>, vertex_t: KeepZoom, at: &At<'_>, out: &mut Rings) -> Common {
    let t = vertex_t;
    let n = p.xy.len();
    let mut kept = Shoelace::default();
    let (mut min, mut min_at) = (GridXY::default(), 0);
    for k in 0..n {
        if !p.keep[k].present(t) {
            continue;
        }
        let q = p.at(k);
        if kept.first.is_none() || q < min {
            (min, min_at) = (q, k);
        }
        kept.add(q);
    }
    let area = kept.area();
    if area == 0 {
        return Common::Collapsed;
    }
    if area < 0 {
        return Common::Undecided;
    }
    let start = out.xy.len();
    let mut last = None;
    for k in (min_at..n).chain(0..min_at) {
        if !p.keep[k].present(t) {
            continue;
        }
        let q = p.at(k);
        if last == Some(q) {
            continue;
        }
        last = Some(q);
        out.xy.push(at.grid.shape_point(q));
    }
    if last == Some(min) && out.xy.len() > start + 1 {
        out.xy.pop();
    }
    if !reduce_ring(&mut out.xy, start) {
        return Common::Collapsed;
    }
    let ring = out.rings.len() as u32;
    out.rings.push(start as u32..out.xy.len() as u32);
    let polygon = out.polygons.len() as u32;
    out.polygons.push(ring..ring + 1);
    out.features.push(polygon..polygon + 1);
    Common::Ring
}

// Twice a ring's signed area, exact while coordinates stay under 2^29.
#[derive(Default)]
struct Shoelace {
    first: Option<GridXY>,
    prev: GridXY,
    sum: i64,
}

impl Shoelace {
    #[inline]
    fn add(&mut self, q: GridXY) {
        if self.first.is_none() {
            self.first = Some(q);
        } else {
            let p = self.prev;
            let t = i64::from(p.x) * i64::from(q.y) - i64::from(q.x) * i64::from(p.y);
            self.sum = self.sum.wrapping_add(t);
        }
        self.prev = q;
    }

    fn area(&self) -> i64 {
        let Some(f) = self.first else {
            return 0;
        };
        let p = self.prev;
        self.sum
            .wrapping_add(i64::from(p.x) * i64::from(f.y) - i64::from(f.x) * i64::from(p.y))
    }
}

struct Clipped {
    found: Found,
    f: usize,
    snapped: bool,
    signed: bool,
}

fn finish(
    rule: &Rule<'_>,
    clipped: Clipped,
    at: &At<'_>,
    s: &mut UnitScratch,
    counts: &mut Counts,
) -> Result<(), BakeError> {
    let Clipped {
        found,
        f,
        snapped,
        signed,
    } = clipped;
    let out = &mut s.out;
    if !snapped {
        snap(out, f, &at.grid);
    }
    if out.features[f].is_empty() {
        out.features.pop();
        counts[Counter::DroppedEmptyAfterClip] += 1;
        return Ok(());
    }
    if signed || (!rule.merge && !feature_valid(out, f, &mut s.valid)) {
        counts[Counter::FeaturesRepaired] += 1;
        s.clock.to(Phase::Union);
        let done = repair(rule.check_union, f, s, counts);
        s.clock.to(Phase::Polygons);
        if !done {
            return Err(at.union_failed());
        }
        if s.out.features.len() == f {
            return Ok(());
        }
    }
    let Found {
        src,
        shard,
        row,
        prog,
        saved,
    } = found;
    let view = &rule.sources[usize::from(src)].shards[usize::from(shard)].view;
    let feature = view.feature(row);
    s.feats.push(OutFeat {
        tiebreak: feature.tiebreak,
        id: feature.id().0,
        part: 0,
        prog,
        saved,
        src,
        shard,
        row,
    });
    Ok(())
}

fn repair(check: bool, f: usize, s: &mut UnitScratch, counts: &mut Counts) -> bool {
    let UnitScratch {
        out,
        groups,
        unioned,
        union: us,
        status,
        ..
    } = s;
    groups.clear();
    let polygons = copy_feature(out, f, &mut groups.rings);
    groups.rings.features.push(polygons);
    groups.groups.push(0..1);
    union(groups, check, Some(TILE_GRID), us, unioned, status);
    counts[Counter::UnionCalls] += 1;
    counts[Counter::UnionVertices] += groups.rings.xy.len() as u64;
    if status[0] == Status::Failed {
        return false;
    }
    status[0].count(counts);
    let p0 = out.features[f].start as usize;
    let r0 = out.polygons[p0].start as usize;
    let x0 = out.rings[r0].start as usize;
    out.features.truncate(f);
    out.polygons.truncate(p0);
    out.rings.truncate(r0);
    out.xy.truncate(x0);
    if !unioned.features[0].is_empty() {
        let polygons = copy_feature(unioned, 0, out);
        out.features.push(polygons);
    }
    true
}

fn copy_feature(src: &Rings, f: usize, dst: &mut Rings) -> Range<u32> {
    let p0 = dst.polygons.len() as u32;
    for p in src.features[f].clone() {
        let r0 = dst.rings.len() as u32;
        for r in src.polygons[p as usize].clone() {
            let xy = &src.rings[r as usize];
            let x0 = dst.xy.len() as u32;
            dst.xy
                .extend_from_slice(&src.xy[xy.start as usize..xy.end as usize]);
            dst.rings.push(x0..dst.xy.len() as u32);
        }
        dst.polygons.push(r0..dst.rings.len() as u32);
    }
    p0..dst.polygons.len() as u32
}

struct Pending {
    first: u32,
    unions: Range<u32>,
    kept: Range<u32>,
    single: Range<u32>,
    members: Range<u32>,
    redo: bool,
}

impl Pending {
    fn needs_redo(&self, groups: &RingGroups, status: &[Status]) -> bool {
        let whole = self.unions.len() == 1
            && groups.groups[self.unions.start as usize].len() == self.members.len();
        !whole
            && status[span(&self.unions)]
                .iter()
                .any(|s| matches!(s, Status::Failed | Status::Moved))
    }
}

fn span(r: &Range<u32>) -> Range<usize> {
    r.start as usize..r.end as usize
}

fn merge(
    rule: &Rule<'_>,
    corners: &[GridXY; 4],
    at: &At<'_>,
    s: &mut UnitScratch,
    counts: &mut Counts,
) -> Result<(), BakeError> {
    let UnitScratch {
        out,
        cols,
        order,
        rank,
        by_row,
        pending,
        alone,
        boxes,
        sweep,
        touched,
        shown,
        groups,
        unioned,
        status,
        union: us,
        valid,
        to_union,
        touch,
        touch_at,
        cluster,
        cluster_of,
        member_valid,
        unite,
        retry,
        retried,
        retry_status,
        clock,
        ..
    } = s;
    let n = out.features.len();
    rank.clear();
    rank.resize(n, 0);
    for (i, &f) in (0u32..).zip(order.iter()) {
        rank[f as usize] = i;
    }
    by_row.clear();
    by_row.extend_from_slice(order);
    by_row.sort_unstable_by(|&a, &b| {
        cols.cmp_rows(a, b)
            .then(rank[a as usize].cmp(&rank[b as usize]))
    });
    shown.clear();
    shown.resize(n, false);
    groups.clear();
    pending.clear();
    alone.clear();
    to_union.clear();
    let (mut count, mut passed, mut fills, mut repaired) = (0, 0, 0, 0);
    for group in by_row.chunk_by(|&a, &b| cols.cmp_rows(a, b).is_eq()) {
        let first = group[0];
        shown[first as usize] = true;
        count += 1;
        if let Some(&fill) = group.iter().find(|&&f| is_square(out, f as usize, corners)) {
            out.features[first as usize] = out.features[fill as usize].clone();
            fills += 1;
            continue;
        }
        boxes.clear();
        boxes.extend(group.iter().map(|&f| bounds(out, f as usize)));
        touching(boxes, sweep, touched);
        touch.clear();
        touch_at.clear();
        for ((k, &f), &t) in (0u32..).zip(group).zip(touched.iter()) {
            if t {
                touch.push(f);
                touch_at.push(k);
            }
        }
        if !touch.is_empty() {
            clock.to(Phase::Union);
            clusters(out, touch, cluster, cluster_of, member_valid);
            clock.to(Phase::Merge);
        }
        let (a0, m0) = (alone.len() as u32, to_union.len() as u32);
        unite.clear();
        let mut c = 0;
        for ((k, &f), &t) in (0u32..).zip(group).zip(touched.iter()) {
            if t {
                to_union.push(f);
                unite.push((touch_at[cluster_of[c] as usize], f, member_valid[c]));
                c += 1;
            } else if feature_valid(out, f as usize, valid) {
                alone.push(f);
            } else {
                to_union.push(f);
                unite.push((k, f, false));
            }
        }
        let a1 = alone.len() as u32;
        if group.len() == 1 {
            if a1 > a0 {
                alone.truncate(a0 as usize);
                passed += 1;
                continue;
            }
            repaired += 1;
        }
        unite.sort_by_key(|u| u.0);
        let g0 = groups.groups.len() as u32;
        for run in unite.chunk_by(|a, b| a.0 == b.0) {
            if let [(_, f, true)] = run {
                alone.push(*f);
                continue;
            }
            let u0 = groups.rings.features.len() as u32;
            for &(_, f, _) in run {
                let polygons = copy_feature(out, f as usize, &mut groups.rings);
                groups.rings.features.push(polygons);
            }
            groups.groups.push(u0..groups.rings.features.len() as u32);
        }
        pending.push(Pending {
            first,
            unions: g0..groups.groups.len() as u32,
            kept: a0..a1,
            single: a1..alone.len() as u32,
            members: m0..to_union.len() as u32,
            redo: false,
        });
    }
    let check = rule.check_union;
    if !groups.groups.is_empty() {
        clock.to(Phase::Union);
        union(groups, check, Some(TILE_GRID), us, unioned, status);
        clock.to(Phase::Merge);
        counts[Counter::UnionCalls] += groups.groups.len() as u64;
        counts[Counter::UnionVertices] += groups.rings.xy.len() as u64;
    }
    retry.clear();
    for p in pending.iter_mut() {
        p.redo = p.needs_redo(groups, status);
        if !p.redo {
            continue;
        }
        let r0 = retry.rings.features.len() as u32;
        for &f in &to_union[span(&p.members)] {
            let polygons = copy_feature(out, f as usize, &mut retry.rings);
            retry.rings.features.push(polygons);
        }
        retry.groups.push(r0..retry.rings.features.len() as u32);
    }
    if !retry.groups.is_empty() {
        clock.to(Phase::Union);
        union(retry, check, Some(TILE_GRID), us, retried, retry_status);
        clock.to(Phase::Merge);
        counts[Counter::UnionFallbacks] += retry.groups.len() as u64;
        counts[Counter::UnionCalls] += retry.groups.len() as u64;
        counts[Counter::UnionVertices] += retry.rings.xy.len() as u64;
    }
    let (mut redone, mut through) = (0, 0);
    for p in pending.iter() {
        let p0 = out.polygons.len() as u32;
        let keep = if p.redo {
            if retry_status[redone] == Status::Failed {
                return Err(at.union_failed());
            }
            retry_status[redone].count(counts);
            copy_feature(retried, redone, out);
            redone += 1;
            span(&p.kept)
        } else {
            for g in span(&p.unions) {
                if status[g] == Status::Failed {
                    return Err(at.union_failed());
                }
                status[g].count(counts);
                copy_feature(unioned, g, out);
            }
            p.kept.start as usize..p.single.end as usize
        };
        through += keep.len() as u64;
        for &m in &alone[keep] {
            for q in out.features[m as usize].clone() {
                let rings = out.polygons[q as usize].clone();
                out.polygons.push(rings);
            }
        }
        let p1 = out.polygons.len() as u32;
        if p1 == p0 {
            shown[p.first as usize] = false;
        } else {
            out.features[p.first as usize] = p0..p1;
        }
    }
    order.retain(|&f| shown[f as usize]);
    counts[Counter::MergeFeaturesIn] += n as u64;
    counts[Counter::MergeGroups] += count;
    counts[Counter::MergePassThrough] += passed + through;
    counts[Counter::MergeFills] += fills;
    counts[Counter::FeaturesRepaired] += repaired;
    counts[Counter::MergeFeaturesOut] += order.len() as u64;
    Ok(())
}

fn bounds(out: &Rings, f: usize) -> [i32; 4] {
    let mut b = [i32::MAX, i32::MAX, i32::MIN, i32::MIN];
    for p in out.features[f].clone() {
        let r = &out.rings[out.polygons[p as usize].start as usize];
        for q in &out.xy[r.start as usize..r.end as usize] {
            b = [b[0].min(q.x), b[1].min(q.y), b[2].max(q.x), b[3].max(q.y)];
        }
    }
    b
}

fn touching(boxes: &[[i32; 4]], sweep: &mut Vec<u32>, touched: &mut Vec<bool>) {
    touched.clear();
    touched.resize(boxes.len(), false);
    sweep.clear();
    sweep.extend(0..boxes.len() as u32);
    sweep.sort_unstable_by_key(|&i| boxes[i as usize][0]);
    for (k, &i) in sweep.iter().enumerate() {
        let a = boxes[i as usize];
        for &j in &sweep[k + 1..] {
            let b = boxes[j as usize];
            if b[0] > a[2] {
                break;
            }
            if b[1] <= a[3] && a[1] <= b[3] {
                touched[i as usize] = true;
                touched[j as usize] = true;
            }
        }
    }
}

fn general(
    rule: &Rule<'_>,
    window: &Window<'_>,
    at: &At<'_>,
    s: &mut UnitScratch,
    counts: &mut Counts,
) -> Result<(), BakeError> {
    let mut gather = std::mem::take(&mut s.gather);
    gather.sort_unstable();
    let done = settle(rule, window, at, &gather, s, counts);
    gather.clear();
    s.gather = gather;
    done
}

fn settle(
    rule: &Rule<'_>,
    window: &Window<'_>,
    at: &At<'_>,
    gather: &[Gathered],
    s: &mut UnitScratch,
    counts: &mut Counts,
) -> Result<(), BakeError> {
    for group in gather.chunk_by(|a, b| (a.src, a.shard, a.row) == (b.src, b.shard, b.row)) {
        let (si, shard_index, row) = (usize::from(group[0].src), group[0].shard, group[0].row);
        let src = &rule.sources[si];
        let Some(dw) = window.dataset(src.ds) else {
            continue;
        };
        let shard = &src.shards[usize::from(shard_index)];
        let view = &shard.view;
        let cut = rule.cut(shard, row);
        let parts = view.parts(row);
        let part_keep = view.part_keep(row);
        let cell = |e: &Gathered| &dw.cells[e.at as usize];
        let apart = group.iter().all(|e| {
            if e.interior {
                return false;
            }
            let c = cell(e);
            let k = e.piece as usize;
            let p = &c.view.pieces[k];
            p.left == 0
                && p.right == 0
                && parts[p.part as usize].role() == PartRole::Outer
                && !Probe::new(at, c.x, c.y).meets(c.view.bbox[k])
        });
        if apart {
            continue;
        }
        let present = |p: u32| {
            let polygon = parts[p as usize].polygon;
            part_keep[p as usize].present(cut.part_t)
                && (polygon == p || part_keep[polygon as usize].present(cut.part_t))
        };
        let Some((prog, saved)) = rule.select(shard, row, &mut s.frame, Some(&mut s.saved), counts)
        else {
            continue;
        };
        let piece = |e: &Gathered| {
            let c = cell(e);
            Probe::new(at, c.x, c.y).piece(&c.view, e.piece as usize)
        };
        let home = |e: &Gathered| {
            let c = cell(e);
            (c.x, c.y) == at.cell
        };
        let holds = |e: &Gathered| {
            let w = &dw.interiors[e.at as usize];
            let (x, y) = at.cell;
            let up = BASE_LEVEL - w.node.z;
            x.div_euclid(CELLS) == w.copy
                && (x.rem_euclid(CELLS) as u32) >> up == w.node.x
                && y >> up == w.node.y
        };
        let UnitScratch {
            out,
            kept,
            pins,
            part,
            smooth: rounding,
            clip,
            ..
        } = &mut *s;
        kept.clear();
        pins.clear();
        part.on.clear();
        let (pinned, smoothing) = (rule.pins(si), rule.smooth.is_some());
        let mut w = 0;
        for ring in group.chunk_by(|a, b| (a.interior, a.part) == (b.interior, b.part)) {
            let p = ring[0].part;
            if !present(p) {
                continue;
            }
            if ring[0].interior {
                if let Some(e) = ring.iter().find(|e| holds(e)) {
                    w += i32::from(dw.interiors[e.at as usize].row.winding);
                }
                continue;
            }
            if let Some(e) = ring.iter().find(|e| home(e)) {
                w += i32::from(cell(e).view.pieces[e.piece as usize].corner);
            }
            tile_part(
                TilePart {
                    n: ring.len(),
                    piece: |i| piece(&ring[i]),
                    ring: true,
                },
                &at.edge,
                cut.vertex_t,
                part,
                kept,
                |forced, keep| {
                    if smoothing {
                        pins.push(forced || (pinned && keep == KeepZoom::MIN));
                    }
                },
            );
        }
        if at.deep {
            let segments = group
                .iter()
                .filter(|e| !e.interior && present(e.part))
                .flat_map(|e| piece(e).segments(true));
            w = winding_step(w, at.cell_corner, GridXY::default(), segments);
        }
        let found = Found {
            src: si as u8,
            shard: shard_index,
            row,
            prog,
            saved,
        };
        if kept.chains.is_empty() && w <= 0 {
            keep_edges(at, found, None, s);
            continue;
        }
        counts[Counter::PathGeneral] += 1;
        let f = out.features.len();
        if let Some(sm) = rule.smooth {
            smooth(kept, Some(pins), sm.radius, sm.tol, rounding);
        }
        let signed = clip_close(kept, at.square, w, clip, out);
        if signed {
            counts[Counter::PathSlow] += 1;
        }
        let made = s.feats.len();
        finish(
            rule,
            Clipped {
                found,
                f,
                snapped: false,
                signed,
            },
            at,
            s,
            counts,
        )?;
        keep_edges(at, found, walled(rule, s, made), s);
    }
    Ok(())
}

fn square_corners(at: &At<'_>) -> [GridXY; 4] {
    let s = at.square;
    let mut corners = [
        (s.min_x, s.min_y),
        (s.max_x, s.min_y),
        (s.max_x, s.max_y),
        (s.min_x, s.max_y),
    ]
    .map(|(x, y)| at.grid.point(GridXY { x, y }));
    corners.sort_unstable();
    corners
}

fn is_square(out: &Rings, f: usize, corners: &[GridXY; 4]) -> bool {
    let p = &out.features[f];
    if p.len() != 1 {
        return false;
    }
    let rings = &out.polygons[p.start as usize];
    if rings.len() != 1 {
        return false;
    }
    let r = &out.rings[rings.start as usize];
    let Ok(mut ring) = <[GridXY; 4]>::try_from(&out.xy[r.start as usize..r.end as usize]) else {
        return false;
    };
    ring.sort_unstable();
    ring == *corners
}

fn vertices(out: &Rings, order: &[u32]) -> u64 {
    order
        .iter()
        .flat_map(|&f| out.features[f as usize].clone())
        .flat_map(|p| out.polygons[p as usize].clone())
        .map(|r| out.rings[r as usize].len() as u64)
        .sum()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use kiln_core::{Pos, along_steps};
    use kiln_geom::{CutPiece, CutScratch, Part, TriScratch, cut, triangulate, winding_at};
    use kiln_store::RangeRow;
    use tessera::{
        END_CUT, Kind, LayerInfo, LineLayer, Manifest, Side, Tile, check_corner, check_seam,
        check_tile,
    };

    use super::*;
    use crate::chain::join_part;
    use crate::line::{ChainRef, Drawing, Drawn, locate};
    use crate::seams::{self, Block, Seams};

    type Stroke = (Vec<Pos>, Vec<KeepZoom>, Vec<(u32, u8)>);

    fn lines(strokes: &[Stroke], t: KeepZoom, node: Node) -> Tile {
        let r = node.rect();
        let frame = Frame {
            x: r.min_x,
            y: r.min_y,
        };
        let (ox, oy) = (-(frame.x >> GRID_SHIFT), -(frame.y >> GRID_SHIFT));
        let cells = CellBox::of(grow(r, (1i64 << 19) >> node.z));
        let grid = TileGrid::new(node, frame, EXTENT);
        let (mut out, mut counts) = (Drawing::default(), Counts::default());
        let inside = |p: &CutPiece| p.end - p.start - u32::from(p.left) - u32::from(p.right);
        for (xy, keep, classes) in strokes {
            let index: Vec<u32> = (0..xy.len() as u32).collect();
            let along: Vec<u32> = std::iter::once(0)
                .chain(xy.windows(2).scan(0, |a, w| {
                    *a += along_steps(w[0], w[1]);
                    Some(*a)
                }))
                .collect();
            let part = Part {
                xy,
                index: &index,
                keep,
                along: &along,
                closed: false,
            };
            let mut s = CutScratch::default();
            let (mut cxy, mut ckeep, mut calong) = (Vec::new(), Vec::new(), Vec::new());
            cut(part, BASE_LEVEL, &mut s, &mut cxy, &mut ckeep, &mut calong);
            let mut read: Vec<CutPiece> = s
                .pieces
                .iter()
                .filter(|p| {
                    (cells.x0..=cells.x1).contains(&i64::from(p.cell[0]))
                        && (cells.y0..=cells.y1).contains(&p.cell[1])
                })
                .copied()
                .collect();
            read.sort_by_key(|p| (p.offset, inside(p)));
            let piece = |i: usize| {
                let p = &read[i];
                let v = p.start as usize..p.end as usize;
                PieceRef {
                    xy: &cxy[v.clone()],
                    keep: &ckeep[v.clone()],
                    along: &calong[v],
                    left: usize::from(p.left),
                    right: usize::from(p.right),
                    offset: p.offset,
                    ox,
                    oy,
                }
            };
            let ranges: Vec<RangeRow> = classes
                .iter()
                .map(|&(start, class)| RangeRow {
                    start,
                    tuple: u32::from(class),
                })
                .collect();
            let (mut links, mut chains) = (Vec::new(), Chains::default());
            let (mut ix, mut al) = (Vec::new(), Vec::new());
            join_part(
                read.len(),
                piece,
                false,
                t,
                &mut links,
                &mut chains,
                |i, _, a| {
                    ix.push(i);
                    al.push(a);
                },
            );
            let mut first = 0;
            for c in &chains.chains {
                let last = first
                    + links[first..]
                        .iter()
                        .position(|&x| !x)
                        .unwrap_or(read.len() - 1 - first);
                let run = first..=last;
                first = last + 1;
                let span = c.xy.start as usize..c.xy.end as usize;
                let (xy, ix, along) = (&chains.xy[span.clone()], &ix[span.clone()], &al[span]);
                if xy.len() < 2 {
                    continue;
                }
                let at = |v: u32| {
                    let i = run.clone().rev().find(|&i| read[i].offset <= v)?;
                    let h = Some(&read[i]).filter(|h| v < h.offset + inside(h))?;
                    let p = piece(i);
                    Some(p.at(p.left + (v - h.offset) as usize))
                };
                let end = read[last].offset + inside(&read[last]);
                let mut bounds = Vec::new();
                let j0 = locate(&ranges, ix, xy, end, at, |b| bounds.push(b));
                let drawn = |j: usize| {
                    Some(Drawn {
                        level: 0,
                        class: classes[j].1,
                    })
                };
                let chain = ChainRef {
                    xy,
                    along,
                    goes_on: [piece(*run.start()).left != 0, piece(last).right != 0],
                };
                let starts = bounds.iter().map(|&b| (b, drawn(b.range as usize)));
                out.chain(&grid, chain, drawn(j0), starts, &mut counts);
            }
        }
        let points = out.write(node);
        Tile {
            layers: if points.is_empty() {
                Vec::new()
            } else {
                vec![tessera::Layer::Lines(LineLayer { layer: 0, points })]
            },
        }
    }

    fn shape(rings: &[(Vec<Pos>, Vec<KeepZoom>)], t: KeepZoom, node: Node) -> Tile {
        let r = node.rect();
        let frame = Frame {
            x: r.min_x,
            y: r.min_y,
        };
        let square = frame.rect(r);
        let edge = TileSquare::new(square);
        let (ox, oy) = (-(frame.x >> GRID_SHIFT), -(frame.y >> GRID_SHIFT));
        let (mut kept, mut part) = (Chains::default(), PartScratch::default());
        let mut w = 0;
        for (xy, keep) in rings {
            let piece = PieceRef {
                xy,
                keep,
                along: &[],
                left: 0,
                right: 0,
                offset: 0,
                ox,
                oy,
            };
            tile_part(
                TilePart {
                    n: 1,
                    piece: |_| piece,
                    ring: true,
                },
                &edge,
                t,
                &mut part,
                &mut kept,
                |_, _| {},
            );
            w += winding_at(GridXY::default(), piece.segments(true));
        }
        if kept.chains.is_empty() && w <= 0 {
            return Tile::default();
        }
        let mut out = Rings::default();
        let signed = clip_close(&kept, square, w, &mut ClipScratch::default(), &mut out);
        snap(&mut out, 0, &TileGrid::new(node, frame, EXTENT));
        if out.features[0].is_empty() {
            return Tile::default();
        }
        if signed || !feature_valid(&out, 0, &mut ValidScratch::default()) {
            let groups = RingGroups {
                rings: out.clone(),
                groups: std::iter::once(0..1).collect(),
            };
            let mut status = Vec::new();
            let us = &mut UnionScratch::default();
            union(&groups, true, Some(TILE_GRID), us, &mut out, &mut status);
            assert_ne!(status[0], Status::Failed, "{node:?}: {rings:?}");
        }
        let mut layer = ShapeLayer::default();
        let (mut corners, mut triangles) = (HashMap::new(), Vec::new());
        for p in out.features.first().cloned().unwrap_or_default() {
            let rings = out.polygons[p as usize].clone();
            triangles.clear();
            assert!(
                triangulate(
                    &out.xy,
                    &out.rings[rings.start as usize..rings.end as usize],
                    &mut TriScratch::default(),
                    &mut triangles,
                ),
                "{node:?}: {rings:?}"
            );
            for &k in &triangles {
                let q = out.xy[k as usize];
                let c = [q.x as u16, q.y as u16];
                let id = *corners.entry(c).or_insert_with(|| {
                    layer.corners.push(c);
                    layer.classes.push(0);
                    layer.corners.len() as u32 - 1
                });
                layer.indices.push(id);
            }
        }
        Tile {
            layers: vec![tessera::Layer::Shapes(layer)],
        }
    }

    #[test]
    fn neighbouring_tiles_agree_exactly_with_no_excuse() {
        const Z: u8 = 12;
        let size = 1u32 << (32 - GRID_SHIFT - u32::from(Z));
        let (tx, ty) = (1000, 1000);
        let mut seed: u64 = 0x1234_5678_9abc_def1;
        let mut rng = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let manifest = Manifest::new(
            1,
            vec![LayerInfo {
                name: "earth".to_owned(),
                kind: Kind::Shapes,
                min_zoom: 0,
                max_zoom: 15,
                classes: vec!["land".to_owned()],
                disputed: Default::default(),
                spacing_px: None,
                cells: None,
            }],
        );
        let t = KeepZoom(50);
        for _ in 0..1500 {
            let coord = |v: u64, base: u32| {
                base + match v % 4 {
                    0 => size * ((v >> 8) % 4) as u32,
                    1 => (size / 2) * ((v >> 8) % 7) as u32,
                    _ => ((v >> 8) % u64::from(4 * size)) as u32,
                } - size / 4
            };
            let mut rings = Vec::new();
            for _ in 0..1 + rng() % 3 {
                let mut xy: Vec<Pos> = Vec::new();
                for _ in 0..3 + rng() % 8 {
                    let p = match xy.len() {
                        k if k >= 2 && rng() % 5 == 0 => xy[(rng() % (k as u64 - 1)) as usize],
                        _ => [coord(rng(), tx * size), coord(rng(), ty * size)],
                    };
                    if xy.last() != Some(&p) {
                        xy.push(p);
                    }
                }
                while xy.len() > 1 && xy.last() == xy.first() {
                    xy.pop();
                }
                if xy.len() < 3 {
                    continue;
                }
                let keep = xy
                    .iter()
                    .map(|_| KeepZoom(if rng() % 3 == 0 { 100 } else { 0 }))
                    .collect();
                rings.push((xy, keep));
            }
            let tiles: Vec<Vec<Tile>> = (0..3)
                .map(|i| {
                    (0..3)
                        .map(|j| {
                            let node = Node {
                                z: Z,
                                x: tx + i,
                                y: ty + j,
                            };
                            shape(&rings, t, node)
                        })
                        .collect()
                })
                .collect();
            for i in 0..3 {
                for j in 0..3 {
                    let pairs = [(i + 1, j, Side::East), (i, j + 1, Side::South)];
                    for (k, l, side) in pairs.into_iter().filter(|p| p.0 < 3 && p.1 < 3) {
                        let seam = check_seam(&manifest, &tiles[i][j], side, &tiles[k][l]);
                        assert!(seam.is_ok(), "{i},{j} {side:?}: {seam:?} for {rings:?}");
                    }
                }
            }
        }

        const LZ: u8 = 13;
        let size = 1i64 << (32 - GRID_SHIFT - u32::from(LZ));
        let (tx, ty) = (4000i64, 4095i64);
        let raw = |x: i64, y: i64| [(tx * size + x) as u32, (ty * size + y) as u32];
        let at = |u: i64, v: i64| raw(4 * u, 4 * v);
        let kept = |n: usize| vec![KeepZoom(0); n];
        let manifest = Manifest::new(
            1,
            vec![LayerInfo {
                name: "transport".to_owned(),
                kind: Kind::Lines,
                min_zoom: 0,
                max_zoom: 15,
                classes: vec!["road".to_owned(), "rail".to_owned()],
                disputed: Default::default(),
                spacing_px: None,
                cells: None,
            }],
        );
        let (edge, hairpin) = (2 * size, 4 * 12000);
        let cases: [(&str, Vec<Stroke>); 4] = [
            (
                "a segment along an edge",
                vec![(
                    vec![
                        at(4000, 1000),
                        at(8192, 3000),
                        at(8192, 20000),
                        at(12000, 23000),
                    ],
                    kept(4),
                    vec![(0, 0)],
                )],
            ),
            (
                "a line through a corner",
                vec![
                    (
                        vec![at(1000, 1000), at(15000, 15000)],
                        kept(2),
                        vec![(0, 0)],
                    ),
                    (vec![at(16000, 384), at(384, 16000)], kept(2), vec![(0, 0)]),
                ],
            ),
            (
                "a hairpin that collapses on snap across a piece boundary",
                [false, true]
                    .map(|back| {
                        let mut xy = vec![
                            at(20000, 4000),
                            raw(edge - 1, hairpin - 1),
                            raw(edge + 1, hairpin + 1),
                            raw(edge - 1, hairpin + 1),
                            at(-80000, 13000),
                        ];
                        if back {
                            xy.reverse();
                        }
                        (xy, kept(5), vec![(0, 0)])
                    })
                    .into(),
            ),
            (
                "a class change at an edge",
                vec![
                    (
                        vec![at(3000, 20000), at(8192, 20500), at(19000, 21000)],
                        kept(3),
                        vec![(0, 0), (1, 1)],
                    ),
                    (
                        vec![at(3000, 23000), at(8192, 23500), at(19000, 24000)],
                        vec![KeepZoom(0), KeepZoom(100), KeepZoom(0)],
                        vec![(0, 0), (1, 1)],
                    ),
                ],
            ),
        ];
        for (name, strokes) in &cases {
            let tiles: Vec<Vec<Tile>> = (0..3)
                .map(|i| {
                    (0..3)
                        .map(|j| {
                            let node = Node {
                                z: LZ,
                                x: (tx + i) as u32,
                                y: (ty + j) as u32,
                            };
                            lines(strokes, t, node)
                        })
                        .collect()
                })
                .collect();
            let cuts = tiles.iter().flatten().flat_map(|t| &t.layers).any(|l| {
                matches!(l, tessera::Layer::Lines(l) if l.points.iter().any(|p| p.end & END_CUT != 0))
            });
            assert!(cuts, "{name}: no line crosses a tile edge");
            for i in 0..3 {
                for j in 0..3 {
                    let tile = check_tile(&manifest, &tiles[i][j]);
                    assert!(tile.is_ok(), "{name}: {i},{j}: {tile:?}");
                    let pairs = [(i + 1, j, Side::East), (i, j + 1, Side::South)];
                    for (k, l, side) in pairs.into_iter().filter(|p| p.0 < 3 && p.1 < 3) {
                        let seam = check_seam(&manifest, &tiles[i][j], side, &tiles[k][l]);
                        assert!(seam.is_ok(), "{name}: {i},{j} {side:?}: {seam:?}");
                    }
                    if i < 2 && j < 2 {
                        let four = [
                            &tiles[i][j],
                            &tiles[i + 1][j],
                            &tiles[i][j + 1],
                            &tiles[i + 1][j + 1],
                        ];
                        let corner = check_corner(&manifest, four);
                        assert!(
                            corner.is_ok(),
                            "{name}: corner {},{}: {corner:?}",
                            i + 1,
                            j + 1
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn yielding_footprints_meet_their_neighbours_whichever_tile_finds_the_border() {
        // A yielding building cut by a grounded volume on a tile border must pass the seam check whichever tile's scan finds that border.
        const Z: u8 = 15;
        let manifest = Manifest::new(
            1,
            vec![LayerInfo {
                name: "buildings".to_owned(),
                kind: Kind::Volumes,
                min_zoom: 0,
                max_zoom: 15,
                classes: vec!["building".to_owned()],
                disputed: Default::default(),
                spacing_px: None,
                cells: None,
            }],
        );
        let e = EXTENT as i32;
        let building = Heights {
            class: 0,
            base: 0,
            top: 100,
        };
        let part = Heights {
            top: 150,
            ..building
        };
        let (b, c) = ((e / 4, 3 * e / 4), (3 * e / 8, 5 * e / 8));
        let cases = [
            ("both in the first tile", (e / 2, e), (3 * e / 4, e)),
            ("both in the second tile", (e, 3 * e / 2), (e, 5 * e / 4)),
            (
                "the building crosses, the part in the first",
                (e / 2, 3 * e / 2),
                (3 * e / 4, e),
            ),
            (
                "the building crosses, the part in the second",
                (e / 2, 3 * e / 2),
                (e, 5 * e / 4),
            ),
        ];
        let first = Node {
            z: Z,
            x: 1000,
            y: 1000,
        };
        for (name, across_b, across_c) in cases {
            let feats = [
                (across_b, b, building, Role::Yields),
                (across_c, c, part, Role::Grounded),
            ];
            for (side, sides, second) in [
                (Side::East, [2, 1], Node { x: 1001, ..first }),
                (Side::South, [8, 4], Node { y: 1001, ..first }),
            ] {
                for seen in [[true, false], [false, true], [true, true]] {
                    let edges = [0, 1].map(|t: usize| {
                        let from = t as i32 * e;
                        let mut s = UnitScratch::default();
                        for &((u0, u1), (v0, v1), h, role) in &feats {
                            let holder = match (u0 == e, u1 == e) {
                                (_, true) => Some(0),
                                (true, _) => Some(1),
                                _ => None,
                            };
                            if let Some(holder) = holder.filter(|_| seen[t]) {
                                s.borders.push(Border {
                                    side: sides[t],
                                    lo: v0 as u16,
                                    hi: v1 as u16,
                                    inward: holder == t,
                                    key: seam_key(h),
                                    role,
                                });
                            }
                            let (u0, u1) = (u0.max(from) - from, u1.min(from + e) - from);
                            if u0 >= u1 {
                                continue;
                            }
                            let f = s.out.features.len() as u32;
                            let at = |u: i32, v: i32| match side {
                                Side::East => GridXY { x: u, y: v },
                                _ => GridXY { x: v, y: u },
                            };
                            let x0 = s.out.xy.len() as u32;
                            let mut ring = [at(u0, v0), at(u1, v0), at(u1, v1), at(u0, v1)];
                            if side != Side::East {
                                ring.reverse();
                            }
                            s.out.xy.extend(ring);
                            s.out.rings.push(x0..x0 + 4);
                            s.out.polygons.push(f..f + 1);
                            s.out.features.push(f..f + 1);
                            s.rows.push(VolumeRow {
                                f,
                                h,
                                yields: role == Role::Yields,
                            });
                            if holder == Some(t) {
                                s.walls.push((f, sides[t], v0 as u16, v1 as u16));
                            }
                        }
                        border_records(0, &s.borders, &mut s.on_edge);
                        let volumes = raise(0, true, 0, &mut s, &mut Counts::default());
                        let tile = Tile {
                            layers: vec![tessera::Layer::Volumes(volumes.expect(name))],
                        };
                        Arc::new(seams::edges(&manifest, &tile, &s.on_edge))
                    });
                    let [a, b] = edges;
                    let check = Seams::new(&manifest, None, None).add(
                        vec![(Block::of(first, Z), a), (Block::of(second, Z), b)],
                        &mut Counts::default(),
                    );
                    assert!(check.is_ok(), "{name}, {side:?}, seen {seen:?}: {check:?}");
                }
            }
        }
    }
}
