use std::collections::HashMap;

use kiln_core::{BASE_LEVEL, Counter, Counts, Frame, GridRect, GridXY, Node, WorldRect};
use kiln_expr::{Frame as ExprFrame, Saved};
use kiln_geom::{
    CellScratch, Chains, ClipScratch, ClusterScratch, RingGroups, Rings, ShapeError, SmoothScratch,
    Status, TileGrid, TileSquare, UnionScratch, ValidScratch, shape_triangles,
};
use kiln_profile::Raised;
use tessera::ShapeLayer;

use crate::BakeError;
use crate::attrs::Columns;
use crate::chain::PartScratch;
use crate::clock::{Clock, Phase};
use crate::labels::LabelScratch;
use crate::line::LineScratch;
use crate::order::layer_order;
use crate::paths::PathScratch;
use crate::row::StoreRow;
use crate::rule::{EXTENT, LayerOut, Rule};
use crate::seams::OnEdge;
use crate::task::RaisedStats;
use crate::volume::{Kept, VolumeRow, VolumeScratch, YieldScratch};
use crate::window::{CellBox, Window};

mod merge;
mod polygons;
mod probe;
mod raised;
mod rings;

use merge::{Pending, merge};
pub(crate) use polygons::scan_blocks;
use polygons::{Gathered, gather_interiors, general, scan_cell};
pub(crate) use probe::{Probe, cell_offset};
use raised::{Border, Role, border_records, heights, seam_key, volumes, walls_beyond, yields};

const WORLD: i64 = 1 << 32;
pub(crate) const TILE_GRID: GridRect = GridRect {
    min_x: 0,
    min_y: 0,
    max_x: EXTENT as i32,
    max_y: EXTENT as i32,
};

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
mod tests;
