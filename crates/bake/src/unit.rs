use std::collections::HashMap;
use std::ops::Range;

use kiln_core::{Counter, Counts, Frame, GRID_SHIFT, GridRect, GridXY, KeepZoom, Node, WorldRect};
use kiln_expr::{Frame as ExprFrame, Saved};
use kiln_geom::{
    CellScratch, Chains, ClipScratch, ClusterScratch, GapScratch, RingGroups, Rings, SmoothScratch,
    Status, TileGrid, TriScratch, UnionScratch, ValidScratch, clip_close, close_gaps, clusters,
    cut_cells, feature_valid, reduce_ring, smooth, snap, triangulate, union,
};
use kiln_store::{BLOCK, CellView, PartRole, PieceRow};
use tessera::ShapeLayer;

use crate::BakeError;
use crate::attrs::{Columns, feature_id, part_gers};
use crate::chain::{PieceRef, join_part};
use crate::clock::{Clock, Phase};
use crate::line::LineScratch;
use crate::order::layer_order;
use crate::row::StoreRow;
use crate::rule::{Cut, EXTENT, LayerOut, Rule, ShardRule};
use crate::window::{CELL_SHIFT, CELLS, CellBox, DatasetWindow, WinCell, Window};

const WORLD: i64 = 1 << 32;
const TILE_GRID: GridRect = GridRect {
    min_x: 0,
    min_y: 0,
    max_x: EXTENT as i32,
    max_y: EXTENT as i32,
};
// Grid steps per base cell side.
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
    // Single-copy units: the features passed over because their box misses the square, with repeats.
    skipped: Vec<(u8, u16, u32)>,
    pub(crate) hits: Vec<u32>,
    kept: Chains,
    pins: Vec<bool>,
    links: Vec<bool>,
    smooth: SmoothScratch,
    clip: ClipScratch,
    valid: ValidScratch,
    groups: RingGroups,
    unioned: Rings,
    status: Vec<Status>,
    union: UnionScratch,
    // Merge: each feature's place in layer order, features by attribute row, the groups settled
    // after the union and the members they keep as they are, member boxes, and what is shown.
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
    gap: GapScratch,
    pub(crate) cols: Columns,
    pub(crate) order: Vec<u32>,
    // Shapes: one feature's cell pieces, its triangles, and the layer's corner of each (x, y, class).
    cells: CellScratch,
    pieces: Rings,
    tri: TriScratch,
    triangles: Vec<u32>,
    corners: HashMap<u64, u32>,
    // Point units: one position per feature in `feats`, and a count per label cell (zero between units).
    pub(crate) points: Vec<GridXY>,
    pub(crate) cell_count: Vec<u32>,
    pub(crate) line: LineScratch,
    // One tile feature id per feature in `feats`, when the layer shows ids.
    pub(crate) ids: Vec<u64>,
    pairs: Vec<(u64, u128)>,
    pub(crate) clock: Clock,
    pub(crate) frame: ExprFrame,
    // The lets the gates of this unit's features computed.
    pub(crate) saved: Saved,
}

impl UnitScratch {
    // `ids` filled from `feats` when the rule shows feature ids.
    // The distinct GERS ids that share a feature id are counted.
    pub(crate) fn feature_ids(&mut self, rule: &Rule<'_>, counts: &mut Counts) {
        if rule.ids {
            self.ids.clear();
            self.pairs.clear();
            for f in &self.feats {
                let gers = part_gers(f.id, f.part);
                let id = feature_id(gers);
                self.ids.push(id);
                self.pairs.push((id, gers));
            }
            self.pairs.sort_unstable();
            self.pairs.dedup();
            let collisions = self.pairs.windows(2).filter(|w| w[0].0 == w[1].0).count();
            counts[Counter::IdCollisions] += collisions as u64;
        }
    }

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
                let shard = &rule.sources[usize::from(f.src)].shards[usize::from(f.shard)];
                let feature = shard.view.feature(f.row);
                let row = StoreRow {
                    columns: &shard.columns,
                    row: f.row,
                    fact: feature.fact,
                    tiebreak: feature.tiebreak,
                };
                (f.prog, f.saved, row)
            },
        );
    }
}

// A selected feature: where it is stored, its class program and its saved lets.
#[derive(Clone, Copy)]
struct Found {
    src: u8,
    shard: u16,
    row: u32,
    prog: u32,
    saved: u32,
}

// One window cell as the scan reads it.
struct ScanCell<'a, 's> {
    src: u8,
    shard: &'a ShardRule<'s>,
    wc: &'a WinCell<'s>,
    probe: Probe,
}

// A piece or interior record of a feature the scan could not settle in its cell, keyed so that a
// sort groups features, then world copies and parts, with each part's pieces in offset order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Gathered {
    src: u8,
    shard: u16,
    row: u32,
    interior: bool,
    copy: i64,
    part: u32,
    offset: u32,
    inside: bool,
    hilbert: u64,
    // Index into the dataset window's cells, or its interiors.
    at: u32,
    piece: u32,
}

// `rect` + tolerance in unwrapped world units: x may extend past the world edge, y is clamped.
pub(crate) fn read_region(rule: &Rule<'_>, rect: WorldRect) -> WorldRect {
    let r = grow(rect, rule.margin);
    WorldRect {
        min_y: r.min_y.max(0),
        max_y: r.max_y.min(WORLD),
        ..r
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

fn shares_area(a: GridRect, b: GridRect) -> bool {
    a.min_x < b.max_x && b.min_x < a.max_x && a.min_y < b.max_y && b.min_y < a.max_y
}

// What every feature of one unit is measured against, in the unit's frame (the tile's origin).
struct At {
    frame: Frame,
    square: GridRect,
    tile: GridRect,
    // Where the read cells' stored geometry is complete: their rectangle.
    complete: GridRect,
    region: WorldRect,
    grid: TileGrid,
    single_copy: bool,
}

impl At {
    // A feature's stored box, moved by a copy's offset, shares no point with the closed square:
    // nothing of it can reach the square (4.3 D's winding at the centre is 0).
    #[inline]
    fn misses(&self, b: [u32; 4], (ox, oy): (i64, i64)) -> bool {
        let sq = self.square;
        i64::from(b[2]) + ox < i64::from(sq.min_x)
            || i64::from(b[0]) + ox > i64::from(sq.max_x)
            || i64::from(b[3]) + oy < i64::from(sq.min_y)
            || i64::from(b[1]) + oy > i64::from(sq.max_y)
    }
}

// The clip square against one cell's piece boxes (2 grid steps per unit from the cell centre,
// saturated): `meets` is conservative, `inside` exact.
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
    fn new(at: &At, x: i64, y: u32) -> Probe {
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

    // For lines: a stretch along a min edge of the square is inside it (`clip_lines`), so a box touching a min edge
    // meets it.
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

    // Bit i: box i meets the square and keep i is present at `t`; at most 64 boxes.
    #[inline]
    fn mask(&self, bbox: &[[i16; 4]], keep: &[KeepZoom], t: KeepZoom) -> u64 {
        bbox.iter()
            .zip(keep)
            .enumerate()
            .fold(0, |m, (i, (&b, &k))| {
                m | u64::from(k.present(t) & self.meets(b)) << i
            })
    }

    // The piece lies strictly inside the open square.
    #[inline]
    fn inside(&self, b: [i16; 4]) -> bool {
        let m = &self.inside;
        i32::from(b[0]) > m[0]
            && i32::from(b[2]) < m[1]
            && i32::from(b[1]) > m[2]
            && i32::from(b[3]) < m[3]
    }

    // The piece box in frame grid steps, or None when saturated.
    fn bounds(&self, b: [i16; 4]) -> Option<[i64; 4]> {
        let (min, max) = (i16::MIN, i16::MAX);
        if b[0] == min || b[1] == min || b[2] == max || b[3] == max {
            return None;
        }
        let half = 1i64 << (CELL_STEPS - 1);
        let (cx, cy) = (
            i64::from(self.rect.min_x) + half,
            i64::from(self.rect.min_y) + half,
        );
        Some([
            cx + 2 * i64::from(b[0]),
            cy + 2 * i64::from(b[1]),
            cx + 2 * i64::from(b[2]),
            cy + 2 * i64::from(b[3]),
        ])
    }

    pub(crate) fn piece<'s>(&self, cell: &CellView<'s>, k: usize) -> PieceRef<'s> {
        let v = cell.vertices(k);
        let p = &cell.pieces[k];
        PieceRef {
            xy: &cell.xy[v.clone()],
            keep: &cell.keep[v],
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

// One shape layer of one tile: scan the window cells, settle each feature on the common or the
// general path, cut exactly at the tile edge, then class, order, cells and triangles pushed to `tile`. Pure.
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
    let at = At {
        frame,
        square: frame.rect(r),
        tile: frame.rect(r),
        complete: frame.rect(b.rect()),
        region,
        grid: TileGrid::new(tile, frame, EXTENT),
        single_copy: b.x0.div_euclid(CELLS) == b.x1.div_euclid(CELLS),
    };
    s.out.clear();
    s.feats.clear();
    s.saved.clear();
    s.gather.clear();
    s.skipped.clear();
    for (si, src) in rule.sources.iter().enumerate() {
        let Some(dw) = window.dataset(src.ds) else {
            continue;
        };
        for y in b.y0..=b.y1 {
            for (wi, wc) in dw.row(y, b.x0, b.x1) {
                scan_cell(rule, si, wi, wc, &at, s, counts);
            }
        }
        gather_interiors(rule, si, dw, &at, &mut s.gather, &mut s.skipped);
    }
    s.skipped.sort_unstable();
    s.skipped.dedup();
    counts[Counter::PathSkippedFeatures] += s.skipped.len() as u64;
    if !s.gather.is_empty() {
        s.clock.to(Phase::Polygons);
        general(rule, window, &at, s, counts);
    }
    if s.feats.is_empty() {
        return Ok(Unit::Empty);
    }
    s.clock.to(Phase::Attributes);
    s.fill(rule, counts);
    s.feature_ids(rule, counts);
    s.clock.to(Phase::Order);
    layer_order(rule, &s.feats, &s.cols, &mut s.order);
    let corners = square_corners(&at);
    if rule.merge {
        s.clock.to(Phase::Merge);
        merge(rule, &corners, s, counts);
        if s.order.is_empty() {
            return Ok(Unit::Empty);
        }
    }
    s.clock.to(Phase::Shapes);
    let fill = matches!(s.order[..], [f] if is_square(&s.out, f as usize, &corners));
    let out = triangles(rule.layer, layer, tile, s)?;
    if out.indices.is_empty() {
        return Ok(Unit::Empty);
    }
    counts[Counter::FeaturesOut] += s.order.len() as u64;
    counts[Counter::VerticesOut] += vertices(&s.out, &s.order);
    counts[Counter::TrianglesOut] += (out.indices.len() / 3) as u64;
    shapes.layers.push(out);
    Ok(if fill { Unit::Fill } else { Unit::Data })
}

// Cells across a tile for the globe's curve: 64 at zoom 0, halving every two zooms, 1 from zoom 12.
fn cells_across(z: u8) -> u32 {
    if z >= 12 { 1 } else { 64 >> (z / 2) }
}

// The unit's features in layer order, cut into cells and triangulated, one corner per (position, class).
fn triangles(
    index: u16,
    layer: &LayerOut,
    tile: Node,
    s: &mut UnitScratch,
) -> Result<ShapeLayer, BakeError> {
    let UnitScratch {
        out,
        order,
        cols,
        cells,
        pieces,
        tri,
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
        let value = cols.text(0, f);
        let Some(class) = value.and_then(|v| layer.classes.iter().position(|c| c.as_bytes() == v))
        else {
            return Err(BakeError::Class {
                tile,
                layer: layer.name.clone(),
                class: value.map(|v| String::from_utf8_lossy(v).into_owned()),
            });
        };
        let class = class as u32;
        let (src, features) = if across == 1 {
            (&*out, f as usize..f as usize + 1)
        } else {
            pieces.clear();
            cut_cells(out, f as usize, across, EXTENT as i32, cells, pieces);
            (&*pieces, 0..pieces.features.len())
        };
        for g in features {
            for p in src.features[g].clone() {
                let rings = &src.polygons[p as usize];
                triangles.clear();
                triangulate(
                    &src.xy,
                    &src.rings[rings.start as usize..rings.end as usize],
                    tri,
                    triangles,
                );
                for &k in triangles.iter() {
                    let q = src.xy[k as usize];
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
    at: &At,
    s: &mut UnitScratch,
    counts: &mut Counts,
) {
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
        if at.single_copy && !hits.is_empty() {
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
            if at.single_copy {
                local_feature(rule, &c, i..done, cut, at, s, counts);
            } else {
                // A feature read in two world copies is settled whole in `general`.
                gather_pieces(&c, wi, i..done, &mut s.gather);
            }
        }
        s.clock.to(Phase::Find);
        s.hits = hits;
        let mut next = ordinary;
        for run in cell.pieces[ordinary..end].chunk_by(|a, b| a.feature == b.feature) {
            let pieces = next..next + run.len();
            next = pieces.end;
            let row = run[0].feature;
            if at.single_copy
                && shard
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
}

fn gather_pieces(c: &ScanCell<'_, '_>, wi: usize, pieces: Range<usize>, out: &mut Vec<Gathered>) {
    let cell = &c.wc.view;
    let copy = c.wc.x.div_euclid(CELLS);
    for k in pieces {
        let p = &cell.pieces[k];
        let inside = cell.vertices(k).len() > usize::from(p.left) + usize::from(p.right);
        out.push(Gathered {
            src: c.src,
            shard: c.wc.shard,
            row: p.feature,
            interior: false,
            copy,
            part: p.part,
            offset: p.offset,
            inside,
            hilbert: cell.hilbert,
            at: wi as u32,
            piece: k as u32,
        });
    }
}

// The ordinary pieces of one run that are present at `t` and may meet the square, as cell piece
// indexes: block rows first, then the pieces of the blocks that pass.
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

// The interior records of the unit's read region; only the general path reads them.
// Those of a feature whose box misses the square go with its pieces.
fn gather_interiors(
    rule: &Rule<'_>,
    si: usize,
    dw: &DatasetWindow<'_>,
    at: &At,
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
        if at.single_copy
            && shards[usize::from(w.shard)]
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
            copy: w.copy,
            part: w.row.part,
            offset: 0,
            inside: false,
            hilbert: 0,
            at: ii as u32,
            piece: 0,
        });
    }
}

// A feature whose every piece is a whole ring of this cell, read in one world copy, with a present
// piece that may meet the square.
fn local_feature(
    rule: &Rule<'_>,
    c: &ScanCell<'_, '_>,
    g: Range<usize>,
    cut: Cut,
    at: &At,
    s: &mut UnitScratch,
    counts: &mut Counts,
) {
    let (shard, probe) = (c.shard, &c.probe);
    let cell = &c.wc.view;
    let row = cell.pieces[g.start].feature;
    let Some((prog, saved)) = rule.select(shard, row, &mut s.frame, Some(&mut s.saved), counts)
    else {
        return;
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
                finish(rule, found, f, true, at, s, counts);
                return;
            }
            Common::Collapsed | Common::Nothing => {
                counts[Counter::PathCommon] += 1;
                counts[Counter::DroppedEmptyAfterClip] += 1;
                return;
            }
            Common::Undecided => {}
        }
    }
    counts[Counter::PathGeneral] += 1;
    let UnitScratch {
        out,
        kept,
        pins,
        links,
        smooth: rounding,
        clip,
        ..
    } = s;
    kept.clear();
    pins.clear();
    let pinned = rule.pins(usize::from(c.src));
    let mut held = false;
    let view = &shard.view;
    for k in g.clone() {
        if cell.piece_keep[k].present(cut.part_t) {
            join_part(
                1,
                |_| probe.piece(cell, k),
                true,
                cut.vertex_t,
                links,
                kept,
                |_, keep| {
                    if pinned {
                        pins.push(keep == KeepZoom::MIN);
                    }
                },
            );
            continue;
        }
        // A hole too small to show lies inside its polygon.
        let part = cell.pieces[k].part;
        let polygon = view.parts(row)[part as usize].polygon;
        if polygon != part && view.part_keep(row)[polygon as usize].present(cut.part_t) {
            held |= shares_area(probe.rect, at.tile);
        }
    }
    let stored = |st: &mut Chains| {
        let parts = view.parts(row);
        let mut extent = Extent::new();
        for k in g.clone() {
            if cell.piece_keep[k].present(cut.part_t) {
                let role = parts[cell.pieces[k].part as usize].role();
                extent.add(probe, cell.bbox[k], role);
            }
        }
        if extent.outside(at) {
            return None;
        }
        for k in g.clone() {
            if cell.piece_keep[k].present(cut.part_t) {
                join_part(
                    1,
                    |_| probe.piece(cell, k),
                    true,
                    KeepZoom::MAX,
                    links,
                    st,
                    |_, _| {},
                );
            }
        }
        Some(at.complete)
    };
    if let Some(sm) = rule.smooth {
        let fixed = pinned.then_some(pins.as_slice());
        smooth(kept, fixed, sm.radius, sm.tol, rounding);
    }
    if clip_close(kept, at.square, at.complete, held, stored, clip, out) {
        counts[Counter::PathSlow] += 1;
    }
    finish(rule, found, f, false, at, s, counts);
}

enum Common {
    Ring,
    // Snapped to nothing.
    Collapsed,
    // The square's side decided without a ring: outside.
    Nothing,
    // The general path decides.
    Undecided,
}

// One ring strictly inside the square, in one fused pass: keep filter, rebase, snap, drop repeats
// and spikes, start at the smallest vertex; equal to clip_close then snap. A kept ring without
// area leaves the side to the stored ring at the square's centre (4.3 D), settled here when the
// stored ring is wound as an outer and cannot hold the centre.
fn common(p: &PieceRef<'_>, vertex_t: KeepZoom, at: &At, out: &mut Rings) -> Common {
    let t = vertex_t;
    let n = p.xy.len();
    let (mut kept, mut stored) = (Shoelace::default(), Shoelace::default());
    let (mut min, mut min_at) = (GridXY::default(), 0);
    let (mut lo, mut hi) = (
        GridXY {
            x: i32::MAX,
            y: i32::MAX,
        },
        GridXY {
            x: i32::MIN,
            y: i32::MIN,
        },
    );
    for k in 0..n {
        let keep = p.keep[k];
        if !keep.present(KeepZoom::MAX) {
            continue;
        }
        let q = p.at(k);
        stored.add(q);
        (lo.x, lo.y, hi.x, hi.y) = (lo.x.min(q.x), lo.y.min(q.y), hi.x.max(q.x), hi.y.max(q.y));
        if !keep.present(t) {
            continue;
        }
        if kept.first.is_none() || q < min {
            (min, min_at) = (q, k);
        }
        kept.add(q);
    }
    let area = kept.area();
    if area == 0 {
        let sq = at.square;
        let probe = [
            (i64::from(sq.min_x) + i64::from(sq.max_x)) | 1,
            (i64::from(sq.min_y) + i64::from(sq.max_y)) | 1,
        ];
        let holds = 2 * i64::from(lo.x) < probe[0]
            && probe[0] < 2 * i64::from(hi.x)
            && 2 * i64::from(lo.y) < probe[1]
            && probe[1] < 2 * i64::from(hi.y);
        let stored = stored.area();
        return if stored == 0 || (stored > 0 && !holds) {
            Common::Nothing
        } else {
            Common::Undecided
        };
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
    // The closing vertex: a run of the smallest vertex that wraps past the ring's end.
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

// Twice a ring's signed area, summed as its vertices come; exact while coordinates stay under 2^29
// (a ring inside a square of the unit frame).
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

// Feature `f` of the unit buffer, just appended: snapped unless done, dropped when empty, repaired
// when invalid, and recorded when it survives.
fn finish(
    rule: &Rule<'_>,
    found: Found,
    f: usize,
    snapped: bool,
    at: &At,
    s: &mut UnitScratch,
    counts: &mut Counts,
) {
    let out = &mut s.out;
    if !snapped {
        snap(out, f, &at.grid);
    }
    if out.features[f].is_empty() {
        out.features.pop();
        counts[Counter::DroppedEmptyAfterClip] += 1;
        return;
    }
    // A merge layer's features are checked, and repaired, in their groups.
    if !rule.merge && !feature_valid(out, f, &mut s.valid) {
        counts[Counter::FeaturesRepaired] += 1;
        s.clock.to(Phase::Union);
        repair(rule.check_union, f, s, counts);
        s.clock.to(Phase::Polygons);
        if s.out.features.len() == f {
            return;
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
}

// Replaces feature `f`, the last one, by its union; drops it when the union leaves nothing valid.
fn repair(check: bool, f: usize, s: &mut UnitScratch, counts: &mut Counts) {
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
}

// Appends feature `f`'s polygons, rings and vertices to `dst`; returns its new polygon range.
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

fn merge(rule: &Rule<'_>, corners: &[GridXY; 4], s: &mut UnitScratch, counts: &mut Counts) {
    let UnitScratch {
        out,
        cols,
        feats,
        ids,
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
        gap: gaps,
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
        if rule.ids {
            let smallest = group.iter().map(|&f| feats[f as usize].id).min();
            ids[first as usize] = feature_id(smallest.unwrap_or(feats[first as usize].id));
        }
        count += 1;
        if let Some(&fill) = group.iter().find(|&&f| is_square(out, f as usize, corners)) {
            out.features[first as usize] = out.features[fill as usize].clone();
            fills += 1;
            continue;
        }
        if let Some(gap) = rule.gap {
            clock.to(Phase::Union);
            let ps = close_gaps(out, group, gap, rule.check_union, gaps, us, counts);
            clock.to(Phase::Merge);
            if ps.is_empty() {
                shown[first as usize] = false;
            } else {
                out.features[first as usize] = ps;
            }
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
            retry_status[redone].count(counts);
            copy_feature(retried, redone, out);
            redone += 1;
            span(&p.kept)
        } else {
            for g in span(&p.unions) {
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
}

// The box of feature `f`'s outer rings: [min x, min y, max x, max y].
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

// Marks every box whose closed area meets another's: a sweep over the boxes by min x.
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

// The features the scan handed on, grouped and settled as 4.3 D says, over every piece and interior
// record of the feature in the read cells.
fn general(
    rule: &Rule<'_>,
    window: &Window<'_>,
    at: &At,
    s: &mut UnitScratch,
    counts: &mut Counts,
) {
    let mut gather = std::mem::take(&mut s.gather);
    gather.sort_unstable();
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
        // Read in two world copies, each copy's box misses the square: as the scan's skip.
        if !at.single_copy
            && view.wide_box(row).is_some_and(|b| {
                group
                    .iter()
                    .all(|e| at.misses(b, copy_offset(at.frame, e.copy)))
            })
        {
            counts[Counter::PathSkippedFeatures] += 1;
            continue;
        }
        // Every piece is a whole outer ring whose box shares no area with the square: the feature
        // adds nothing, whatever its keeps (a hole would put the square inside its polygon).
        let apart = group.iter().all(|e| {
            if e.interior {
                return false;
            }
            let c = cell(e);
            let k = e.piece as usize;
            let p = &c.view.pieces[k];
            p.left == 0
                && p.right == 0
                && parts[p.part as usize].role() == kiln_store::PartRole::Outer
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
        let mut extent = Extent::new();
        for e in group {
            if e.interior {
                extent.known = false;
                break;
            }
            if present(e.part) {
                let c = cell(e);
                let probe = Probe::new(at, c.x, c.y);
                extent.add(
                    &probe,
                    c.view.bbox[e.piece as usize],
                    parts[e.part as usize].role(),
                );
            }
        }
        if extent.miss && extent.outside(at) {
            counts[Counter::DroppedEmptyAfterClip] += 1;
            continue;
        }
        let Some((prog, saved)) = rule.select(shard, row, &mut s.frame, Some(&mut s.saved), counts)
        else {
            continue;
        };
        let in_tile = |e: &Gathered| {
            let rect = if e.interior {
                let w = &dw.interiors[e.at as usize];
                at.frame.world_copy(w.copy).rect(w.node.rect())
            } else {
                let c = cell(e);
                Probe::new(at, c.x, c.y).rect
            };
            shares_area(rect, at.tile)
        };
        let same_part = |a: &Gathered, b: &Gathered| {
            (a.interior, a.copy, a.part) == (b.interior, b.copy, b.part)
        };
        let piece = |e: &Gathered| {
            let c = cell(e);
            Probe::new(at, c.x, c.y).piece(&c.view, e.piece as usize)
        };
        let UnitScratch {
            out,
            kept,
            pins,
            links,
            smooth: rounding,
            clip,
            ..
        } = &mut *s;
        kept.clear();
        pins.clear();
        let pinned = rule.pins(si);
        let mut held = false;
        for part in group.chunk_by(same_part) {
            let p = part[0].part;
            if !present(p) {
                let polygon = parts[p as usize].polygon;
                if polygon != p && present(polygon) {
                    held |= part.iter().any(in_tile);
                }
            } else if part[0].interior {
                held |= part.iter().any(in_tile);
            } else {
                join_part(
                    part.len(),
                    |i| piece(&part[i]),
                    true,
                    cut.vertex_t,
                    links,
                    kept,
                    |_, keep| {
                        if pinned {
                            pins.push(keep == KeepZoom::MIN);
                        }
                    },
                );
            }
        }
        if kept.chains.is_empty() && !held {
            continue;
        }
        counts[Counter::PathGeneral] += 1;
        let stored = |st: &mut Chains| {
            if extent.outside(at) {
                return None;
            }
            for part in group.chunk_by(same_part) {
                if present(part[0].part) && !part[0].interior {
                    join_part(
                        part.len(),
                        |i| piece(&part[i]),
                        true,
                        KeepZoom::MAX,
                        links,
                        st,
                        |_, _| {},
                    );
                }
            }
            Some(at.complete)
        };
        let f = out.features.len();
        if let Some(sm) = rule.smooth {
            let fixed = pinned.then_some(pins.as_slice());
            smooth(kept, fixed, sm.radius, sm.tol, rounding);
        }
        if clip_close(kept, at.square, at.complete, held, stored, clip, out) {
            counts[Counter::PathSlow] += 1;
        }
        let found = Found {
            src: si as u8,
            shard: shard_index,
            row,
            prog,
            saved,
        };
        finish(rule, found, f, false, at, s, counts);
    }
    gather.clear();
    s.gather = gather;
}

// The boxes of a feature's present rings in the unit frame, in grid steps: what 4.3 D's rule would
// find at the square's centre when no kept ring reaches the square, without the stored rings.
struct Extent {
    b: [i64; 4],
    // The smallest min x of an outer ring's box, and of a hole's.
    outer_x: i64,
    hole_x: i64,
    // No present ring's box meets the square.
    miss: bool,
    // Every present ring is a polygon ring with an unsaturated box, and no interior record is read.
    known: bool,
}

impl Extent {
    fn new() -> Extent {
        Extent {
            b: [i64::MAX, i64::MAX, i64::MIN, i64::MIN],
            outer_x: i64::MAX,
            hole_x: i64::MAX,
            miss: true,
            known: true,
        }
    }

    fn add(&mut self, probe: &Probe, bbox: [i16; 4], role: PartRole) {
        self.miss &= !probe.meets(bbox);
        let (Some(r), PartRole::Outer | PartRole::Inner) = (probe.bounds(bbox), role) else {
            self.known = false;
            return;
        };
        let b = &mut self.b;
        *b = [
            b[0].min(r[0]),
            b[1].min(r[1]),
            b[2].max(r[2]),
            b[3].max(r[3]),
        ];
        let x = if role == PartRole::Outer {
            &mut self.outer_x
        } else {
            &mut self.hole_x
        };
        *x = (*x).min(r[0]);
    }

    // The stored rings cannot hold the square's centre: each closes inside the read cells, no ring's
    // box holds the centre, and an outer ring lies left of every hole, so the outermost ring is an
    // outer and no background winding is added.
    fn outside(&self, at: &At) -> bool {
        let b = self.b;
        if !self.known || b[0] > b[2] {
            return self.known;
        }
        let q = at.complete;
        let inside = i64::from(q.min_x) < b[0]
            && i64::from(q.min_y) < b[1]
            && b[2] < i64::from(q.max_x)
            && b[3] < i64::from(q.max_y);
        let sq = at.square;
        let px = i64::from(sq.min_x) + i64::from(sq.max_x);
        let py = i64::from(sq.min_y) + i64::from(sq.max_y);
        let holds = 2 * b[0] <= px && px <= 2 * b[2] && 2 * b[1] <= py && py <= 2 * b[3];
        inside && !holds && self.outer_x.saturating_add(2) <= self.hole_x
    }
}

// The clip square in tile units, sorted: the corners of a fill's one ring.
fn square_corners(at: &At) -> [GridXY; 4] {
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

// Feature `f` is one polygon whose only ring is the clip square.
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
