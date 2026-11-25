use kiln_core::{Counter, Counts, Frame, GRID_SHIFT, GridRect, GridXY, Node};
use kiln_geom::TileGrid;
use kiln_mlt::{Geometry, LayerView, encode_layer};
use kiln_store::BLOCK;

use crate::attrs::recycle;
use crate::clock::Phase;
use crate::order::layer_order;
use crate::rule::{LabelCells, LayerOut, Rule};
use crate::unit::{OutFeat, Probe, Unit, UnitScratch, scan_blocks};
use crate::window::{CellBox, WinCell, Window};

// One point layer of one tile: the points of the tile's half-open square that the rule shows, the
// label grid, then attributes, order and the frame appended to `bytes`. Pure.
pub(crate) fn unit(
    rule: &Rule<'_>,
    layer: &LayerOut,
    tile: Node,
    window: &Window<'_>,
    s: &mut UnitScratch,
    counts: &mut Counts,
    bytes: &mut Vec<u8>,
) -> Unit {
    let r = tile.rect();
    let frame = Frame {
        x: r.min_x,
        y: r.min_y,
    };
    let side = 1i64 << (32 - GRID_SHIFT - u32::from(tile.z));
    // One step wider than the tile, so that the box probe passes every point on the tile's edges.
    let probe_square = GridRect {
        min_x: -1,
        min_y: -1,
        max_x: (side + 1) as i32,
        max_y: (side + 1) as i32,
    };
    let b = CellBox::of(r);
    s.feats.clear();
    s.saved.clear();
    s.points.clear();
    let mut tested = 0;
    for (si, src) in rule.sources.iter().enumerate() {
        let Some(dw) = window.dataset(src.ds) else {
            continue;
        };
        for y in b.y0..=b.y1 {
            for (_, wc) in dw.row(y, b.x0, b.x1) {
                let probe = Probe::at(frame, probe_square, wc.x, wc.y);
                tested += scan_cell(rule, si, wc, &probe, side, s, counts);
            }
        }
    }
    counts[Counter::PointsTested] += tested;
    counts[Counter::PointsMatched] += s.feats.len() as u64;
    if s.feats.is_empty() {
        return Unit::Empty;
    }
    s.clock.to(Phase::Attributes);
    s.fill(rule, counts);
    s.feature_ids(rule, counts);
    s.clock.to(Phase::Order);
    layer_order(rule, &s.feats, &s.cols, &mut s.order);
    if let Some(g) = rule.grid {
        s.clock.to(Phase::Points);
        let dropped = thin(g, tile.z, &s.points, &mut s.order, &mut s.cell_count);
        counts[Counter::PointsDroppedGrid] += dropped;
    }
    if s.order.is_empty() {
        return Unit::Empty;
    }
    s.clock.to(Phase::Encode);
    let grid = TileGrid::new(tile, frame, rule.extent);
    for &f in &s.order {
        let p = &mut s.points[f as usize];
        *p = grid.point(*p);
    }
    let attrs = s.cols.views(layer, std::mem::take(&mut s.views));
    let view = LayerView {
        name: &layer.name,
        extent: rule.extent,
        order: &s.order,
        ids: rule.ids.then_some(&s.ids[..]),
        geometry: Geometry::Points(&s.points),
        attrs: &attrs,
    };
    encode_layer(&view, &mut s.enc, bytes);
    s.views = recycle(attrs);
    let n = s.order.len() as u64;
    counts[Counter::PointsOut] += n;
    counts[Counter::FeaturesOut] += n;
    counts[Counter::VerticesOut] += n;
    Unit::Data
}

// The points of one window cell inside the tile (`side` grid steps from the frame origin) that the
// rule shows, pushed to the unit's features; returns how many it tested against the rule.
fn scan_cell(
    rule: &Rule<'_>,
    si: usize,
    wc: &WinCell<'_>,
    probe: &Probe,
    side: i64,
    s: &mut UnitScratch,
    counts: &mut Counts,
) -> u64 {
    let shard = &rule.sources[si].shards[usize::from(wc.shard)];
    let cell = &wc.view;
    let mut tested = 0;
    let (mut start, mut block) = (0usize, 0usize);
    for run in cell.runs {
        let (first, ordinary, end) = (start, run.ordinary as usize, run.end as usize);
        let blocks = block..block + (ordinary - first).div_ceil(BLOCK);
        (start, block) = (end, blocks.end);
        let Some(cut) = rule.run_cut(shard, run.class) else {
            counts[Counter::DropClassRuns] += 1;
            continue;
        };
        s.hits.clear();
        scan_blocks(
            cell,
            first..ordinary,
            blocks,
            probe,
            cut.part_t,
            &mut s.hits,
            counts,
        );
        // Points of features spread over more than one cell.
        for k in ordinary..end {
            if cell.piece_keep[k].present(cut.part_t) && probe.meets(cell.bbox[k]) {
                s.hits.push(k as u32);
            }
        }
        if s.hits.is_empty() {
            continue;
        }
        s.clock.to(Phase::Points);
        for &k in &s.hits {
            let p = &cell.pieces[k as usize];
            let v = p.vertex as usize;
            let [x, y] = cell.xy[v];
            let (qx, qy) = (i64::from(x) + probe.ox, i64::from(y) + probe.oy);
            if !((0..side).contains(&qx) && (0..side).contains(&qy))
                || !cell.keep[v].present(cut.vertex_t)
            {
                continue;
            }
            tested += 1;
            let Some((prog, saved)) =
                rule.select(shard, p.feature, &mut s.frame, Some(&mut s.saved), counts)
            else {
                continue;
            };
            let f = shard.view.feature(p.feature);
            s.feats.push(OutFeat {
                tiebreak: f.tiebreak,
                id: f.id().0,
                part: p.part,
                prog,
                saved,
                src: si as u8,
                shard: wc.shard,
                row: p.feature,
            });
            s.points.push(GridXY {
                x: qx as i32,
                y: qy as i32,
            });
        }
        s.clock.to(Phase::Find);
    }
    tested
}

// Keeps the first `limit` points of each label cell in `order`; a cell is the tile's quadtree node
// `level` levels down, read from tile grid steps by a shift. `count` is zero before and after.
fn thin(
    g: LabelCells,
    z: u8,
    points: &[GridXY],
    order: &mut Vec<u32>,
    count: &mut Vec<u32>,
) -> u64 {
    let side = 32 - GRID_SHIFT - u32::from(z);
    let shift = side.saturating_sub(g.level);
    let level = side - shift;
    let cell = |p: GridXY| ((p.y as usize >> shift) << level) | (p.x as usize >> shift);
    if count.len() < 1 << (2 * level) {
        count.resize(1 << (2 * level), 0);
    }
    let before = order.len();
    order.retain(|&f| {
        let c = &mut count[cell(points[f as usize])];
        *c += 1;
        *c <= g.limit
    });
    for &p in points {
        count[cell(p)] = 0;
    }
    (before - order.len()) as u64
}
