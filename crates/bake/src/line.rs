use std::ops::Range;

use kiln_core::{Counter, Counts, Frame, GridRect, GridXY, Node};
use kiln_expr::Frame as ExprFrame;
use kiln_geom::{Chains, Lines, TileGrid, clip_lines, snap_lines};
use kiln_mlt::{Geometry, LayerView, encode_layer};
use kiln_store::BLOCK;

use crate::attrs::recycle;
use crate::chain::{PieceRef, join_part};
use crate::clock::{Clock, Phase};
use crate::join::{JoinScratch, join};
use crate::order::layer_order;
use crate::row::StoreRow;
use crate::rule::{LayerOut, NONE, Rule, ShardRule};
use crate::unit::{
    OutFeat, Probe, Unit, UnitScratch, cell_offset, clip_rect, read_region, scan_blocks,
};
use crate::window::{CELLS, CellBox, DatasetWindow, WinCell, Window};

// One thread's buffers for line units; nothing in them outlives a unit but capacity.
#[derive(Default)]
pub(crate) struct LineScratch {
    found: Vec<u32>,
    hits: Vec<Hit>,
    seq: Vec<Hit>,
    links: Vec<bool>,
    // Every kept chain of the unit in frame grid steps, and each vertex's stroke vertex index.
    chains: Chains,
    index: Vec<u32>,
    metas: Vec<ChainMeta>,
    bounds: Vec<Bound>,
    // `row_key`s of the ranges the chains show; sorted and distinct once gathered.
    tuples: Vec<u128>,
    span: Vec<GridXY>,
    out: Lines,
    // Per output feature: its key in `tuples`.
    rows: Vec<u32>,
    join: JoinScratch,
}

// A piece of a stroke the unit reads, sorted so that a stroke's pieces of one world copy follow the
// stroke: by first inside vertex, a piece with no inside vertex before the one it leads to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Hit {
    src: u8,
    shard: u16,
    row: u32,
    copy: i64,
    part: u32,
    offset: u32,
    // Inside vertices.
    count: u32,
    // Index into the dataset window's cells.
    at: u32,
    piece: u32,
}

// One kept chain with two or more vertices.
struct ChainMeta {
    src: u8,
    shard: u16,
    row: u32,
    prog: u32,
    xy: Range<u32>,
    bounds: Range<u32>,
    // The stroke's range in effect at the chain's start.
    first: u32,
}

// Where range `range` starts on a chain: at its kept vertex k (`exact`), or at `p` on the kept
// segment ending at vertex k.
#[derive(Clone, Copy)]
struct Bound {
    range: u32,
    k: u32,
    p: GridXY,
    exact: bool,
}

// What a scan of one dataset measures against.
struct Scan<'a, 's> {
    rule: &'a Rule<'s>,
    si: usize,
    dw: &'a DatasetWindow<'s>,
    frame: Frame,
    square: GridRect,
    cells: CellBox,
}

impl<'s> Scan<'_, 's> {
    #[inline]
    fn piece(&self, h: &Hit) -> PieceRef<'s> {
        let c = &self.dw.cells[h.at as usize];
        let (ox, oy) = cell_offset(self.frame, c.x);
        let k = h.piece as usize;
        let v = c.view.vertices(k);
        let p = &c.view.pieces[k];
        PieceRef {
            xy: &c.view.xy[v.clone()],
            keep: &c.view.keep[v],
            left: usize::from(p.left),
            right: usize::from(p.right),
            offset: p.offset,
            ox,
            oy,
        }
    }
}

// One projected row: a class program over a range tuple, and the stroke when the rule reads it.
fn row_key(prog: u32, src: u8, shard: u16, stroke: u32, tuple: u32) -> u128 {
    u128::from(prog) << 96
        | u128::from(src) << 88
        | u128::from(shard) << 72
        | u128::from(stroke) << 32
        | u128::from(tuple)
}

// One line layer of one tile: the kept chains of the strokes whose pieces meet the clip square, one
// feature per (chain, span) clipped and snapped, then attributes from the spans' tuples, order and
// the frame appended to `bytes`. Pure.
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
    let square = frame.rect(clip_rect(rule, tile));
    let cells = CellBox::of(read_region(rule, tile));
    let l = &mut s.line;
    l.clear();
    s.feats.clear();
    for (si, src) in rule.sources.iter().enumerate() {
        let Some(dw) = window.dataset(src.ds) else {
            continue;
        };
        let sc = Scan {
            rule,
            si,
            dw,
            frame,
            square,
            cells,
        };
        for y in cells.y0..=cells.y1 {
            for (wi, wc) in dw.row(y, cells.x0, cells.x1) {
                scan_cell(&sc, wi, wc, l, &mut s.clock, &mut s.frame, counts);
            }
        }
        if !l.hits.is_empty() {
            s.clock.to(Phase::Lines);
            strokes(&sc, l, &mut s.frame, counts);
            s.clock.to(Phase::Find);
        }
    }
    if s.line.metas.is_empty() {
        return Unit::Empty;
    }
    s.clock.to(Phase::Attributes);
    project(rule, s, counts);
    s.clock.to(Phase::Lines);
    let grid = TileGrid::new(tile, frame, rule.extent);
    spans(rule, square, &grid, s, counts);
    if let Some(min_px) = rule.min_length {
        s.clock.to(Phase::Merge);
        let corner = |x, y| grid.point(GridXY { x, y });
        let (lo, hi) = (
            corner(square.min_x, square.min_y),
            corner(square.max_x, square.max_y),
        );
        let edge = GridRect {
            min_x: lo.x,
            min_y: lo.y,
            max_x: hi.x,
            max_y: hi.y,
        };
        let l = &mut s.line;
        join(
            min_px,
            rule.ids,
            rule.tolerance_px,
            rule.extent,
            edge,
            &s.cols,
            &mut l.out,
            &mut s.feats,
            &mut l.rows,
            &mut l.join,
            counts,
        );
    }
    if s.feats.is_empty() {
        return Unit::Empty;
    }
    s.clock.to(Phase::Attributes);
    s.cols.expand(&s.line.rows);
    s.clock.to(Phase::Order);
    layer_order(rule, &s.feats, &s.cols, &mut s.order);
    s.feature_ids(rule, counts);
    s.clock.to(Phase::Encode);
    let out = &s.line.out;
    let attrs = s.cols.views(layer, std::mem::take(&mut s.views));
    let view = LayerView {
        name: &layer.name,
        extent: rule.extent,
        order: &s.order,
        ids: rule.ids.then_some(&s.ids[..]),
        geometry: Geometry::Lines(kiln_mlt::Lines {
            features: &out.features,
            lines: &out.lines,
            xy: &out.xy,
        }),
        attrs: &attrs,
    };
    encode_layer(&view, &mut s.enc, bytes);
    s.views = recycle(attrs);
    let n = s.order.len() as u64;
    let vertices = out.xy.len() as u64;
    counts[Counter::FeaturesOut] += n;
    counts[Counter::LineSpansOut] += n;
    counts[Counter::VerticesOut] += vertices;
    counts[Counter::LineVerticesOut] += vertices;
    Unit::Data
}

impl LineScratch {
    fn clear(&mut self) {
        self.hits.clear();
        self.chains.clear();
        self.index.clear();
        self.metas.clear();
        self.bounds.clear();
        self.tuples.clear();
        self.out.clear();
        self.rows.clear();
    }
}

// The stroke pieces of one window cell that are present at the part threshold and may meet the
// square: a stroke wholly in the cell (one ordinary piece) becomes its chain at once, other pieces
// are gathered for `strokes`.
fn scan_cell(
    sc: &Scan<'_, '_>,
    wi: usize,
    wc: &WinCell<'_>,
    l: &mut LineScratch,
    clock: &mut Clock,
    frame: &mut ExprFrame,
    counts: &mut Counts,
) {
    let rule = sc.rule;
    let shard = &rule.sources[sc.si].shards[usize::from(wc.shard)];
    let cell = &wc.view;
    let probe = Probe::at(sc.frame, sc.square, wc.x, wc.y).with_min_edges();
    let copy = wc.x.div_euclid(CELLS);
    let hit = |k: usize| {
        let p = &cell.pieces[k];
        Hit {
            src: sc.si as u8,
            shard: wc.shard,
            row: p.feature,
            copy,
            part: p.part,
            offset: p.offset,
            count: (cell.vertices(k).len() - usize::from(p.left) - usize::from(p.right)) as u32,
            at: wi as u32,
            piece: k as u32,
        }
    };
    let mut found = std::mem::take(&mut l.found);
    let (mut start, mut block) = (0usize, 0usize);
    for run in cell.runs {
        let (first, ordinary, end) = (start, run.ordinary as usize, run.end as usize);
        let blocks = block..block + (ordinary - first).div_ceil(BLOCK);
        (start, block) = (end, blocks.end);
        let Some(cut) = rule.run_cut(shard, run.class) else {
            counts[Counter::DropClassRuns] += 1;
            continue;
        };
        found.clear();
        scan_blocks(
            cell,
            first..ordinary,
            blocks,
            &probe,
            cut.part_t,
            &mut found,
            counts,
        );
        counts[Counter::LinePiecesHit] += found.len() as u64;
        if !found.is_empty() {
            clock.to(Phase::Lines);
            for &k in &found {
                let h = hit(k as usize);
                let Some((prog, _)) = rule.select(shard, h.row, frame, None, counts) else {
                    continue;
                };
                l.seq.clear();
                l.seq.push(h);
                stroke(sc, shard, prog, l, counts);
            }
            clock.to(Phase::Find);
        }
        let before = l.hits.len();
        for k in ordinary..end {
            if cell.piece_keep[k].present(cut.part_t) && probe.meets(cell.bbox[k]) {
                l.hits.push(hit(k));
            }
        }
        counts[Counter::LinePiecesHit] += (l.hits.len() - before) as u64;
    }
    l.found = found;
}

// The gathered pieces by stroke and world copy: a stroke whose hit pieces skip pieces of it reads
// every piece of it in the read cells between its first and last hit, so that its chains are those
// of the read cells.
fn strokes(sc: &Scan<'_, '_>, l: &mut LineScratch, frame: &mut ExprFrame, counts: &mut Counts) {
    let mut hits = std::mem::take(&mut l.hits);
    hits.sort_unstable();
    let same =
        |a: &Hit, b: &Hit| (a.shard, a.row, a.copy, a.part) == (b.shard, b.row, b.copy, b.part);
    for group in hits.chunk_by(same) {
        let h = group[0];
        let shard = &sc.rule.sources[sc.si].shards[usize::from(h.shard)];
        let Some((prog, _)) = sc.rule.select(shard, h.row, frame, None, counts) else {
            continue;
        };
        if group
            .windows(2)
            .any(|w| w[1].offset > w[0].offset + w[0].count)
        {
            counts[Counter::LineGapLookups] += 1;
            let code = shard.view.feature(h.row).class;
            look_up(sc, group, code, &mut l.seq);
        } else {
            l.seq.clear();
            l.seq.extend_from_slice(group);
        }
        stroke(sc, shard, prog, l, counts);
    }
    hits.clear();
    l.hits = hits;
}

// Every piece of the group's stroke and world copy in the read cells from its first hit to its last,
// in stroke order.
fn look_up(sc: &Scan<'_, '_>, group: &[Hit], class: u16, seq: &mut Vec<Hit>) {
    let (h, last) = (group[0], group[group.len() - 1]);
    let (lo, hi) = ((h.offset, h.count), (last.offset, last.count));
    let b = sc.cells;
    seq.clear();
    for y in b.y0..=b.y1 {
        for (wi, wc) in sc.dw.row(y, b.x0, b.x1) {
            if wc.shard != h.shard || wc.x.div_euclid(CELLS) != h.copy {
                continue;
            }
            let cell = &wc.view;
            for run in cell.runs.iter().filter(|r| r.class == class) {
                let rest = run.ordinary as usize..run.end as usize;
                let pieces = &cell.pieces[rest.clone()];
                let key = (h.row, h.part, lo.0);
                let a = pieces.partition_point(|p| (p.feature, p.part, p.offset) < key);
                for (k, p) in pieces.iter().enumerate().skip(a) {
                    if (p.feature, p.part) != (h.row, h.part) || p.offset > hi.0 {
                        break;
                    }
                    let k = rest.start + k;
                    let count = cell.vertices(k).len() - usize::from(p.left) - usize::from(p.right);
                    let at = (p.offset, count as u32);
                    if at < lo || at > hi {
                        continue;
                    }
                    seq.push(Hit {
                        offset: p.offset,
                        count: count as u32,
                        at: wi as u32,
                        piece: k as u32,
                        ..h
                    });
                }
            }
        }
    }
    seq.sort_unstable();
}

// The kept chains of the stroke pieces in `l.seq` (one stroke, one world copy, stroke order), each
// with the starts of the ranges it shows located on it.
fn stroke(
    sc: &Scan<'_, '_>,
    shard: &ShardRule<'_>,
    prog: u32,
    l: &mut LineScratch,
    counts: &mut Counts,
) {
    let LineScratch {
        seq,
        links,
        chains,
        index,
        metas,
        bounds,
        tuples,
        ..
    } = l;
    let h0 = seq[0];
    let ranges = shard.view.ranges(h0.row);
    let stroke = if sc.rule.stroke_rows { h0.row } else { 0 };
    let key = |tuple: u32| row_key(prog, h0.src, h0.shard, stroke, tuple);
    if ranges.is_empty() {
        return;
    }
    let n = seq.len();
    let c0 = chains.chains.len();
    join_part(
        n,
        |i| sc.piece(&seq[i]),
        false,
        sc.rule.programs[prog as usize].cut.vertex_t,
        links,
        chains,
        Some(index),
        None,
    );
    let mut first = 0;
    for c in c0..chains.chains.len() {
        let last = first
            + links[first..]
                .iter()
                .position(|&x| !x)
                .unwrap_or(n - 1 - first);
        let run = &seq[first..=last];
        first = last + 1;
        let span = chains.chains[c].xy.clone();
        let xy = &chains.xy[span.start as usize..span.end as usize];
        let ix = &index[span.start as usize..span.end as usize];
        if xy.len() < 2 {
            continue;
        }
        counts[Counter::LineChains] += 1;
        // Range starts outside the run's inside vertices lie in pieces the unit does not read, whose
        // projections fall outside the square: they are absorbed at the chain's ends.
        let end = run[run.len() - 1].offset + run[run.len() - 1].count;
        let j0 = ranges.partition_point(|r| r.start <= ix[0]).max(1) - 1;
        let b0 = bounds.len() as u32;
        let mut k = 0;
        for (j, r) in ranges.iter().enumerate().skip(j0 + 1) {
            if r.start >= end {
                break;
            }
            k += ix[k..].partition_point(|&i| i < r.start);
            if k == 0 || k >= xy.len() {
                continue;
            }
            let (p, exact) = if ix[k] == r.start {
                (xy[k], true)
            } else {
                let q = run.partition_point(|h| h.offset <= r.start);
                let Some(h) = q
                    .checked_sub(1)
                    .map(|q| &run[q])
                    .filter(|h| r.start < h.offset + h.count)
                else {
                    continue;
                };
                let piece = sc.piece(h);
                let v = piece.at(piece.left + (r.start - h.offset) as usize);
                (on_segment(v, xy[k - 1], xy[k]), false)
            };
            bounds.push(Bound {
                range: j as u32,
                k: k as u32,
                p,
                exact,
            });
            tuples.push(key(r.tuple));
        }
        tuples.push(key(ranges[j0].tuple));
        metas.push(ChainMeta {
            src: h0.src,
            shard: h0.shard,
            row: h0.row,
            prog,
            xy: span,
            bounds: b0..bounds.len() as u32,
            first: j0 as u32,
        });
    }
}

// The vertex at `p`, dropped by the keep filter, projected onto the kept segment a-b over it.
fn on_segment(p: GridXY, a: GridXY, b: GridXY) -> GridXY {
    let d = |u: i32, v: i32| i64::from(u) - i64::from(v);
    let (dx, dy) = (d(b.x, a.x), d(b.y, a.y));
    let len2 = dx * dx + dy * dy;
    if len2 == 0 {
        return a;
    }
    let dot = d(p.x, a.x) * dx + d(p.y, a.y) * dy;
    let t = (dot as f64 / len2 as f64).clamp(0.0, 1.0);
    GridXY {
        x: a.x + (t * dx as f64).round_ties_even() as i32,
        y: a.y + (t * dy as f64).round_ties_even() as i32,
    }
}

// Each distinct row the chains show evaluated once: its gate on the range, then its columns.
fn project(rule: &Rule<'_>, s: &mut UnitScratch, counts: &mut Counts) {
    let UnitScratch {
        line,
        cols,
        frame,
        saved,
        ..
    } = s;
    let keys = &mut line.tuples;
    keys.sort_unstable();
    keys.dedup();
    counts[Counter::LineTuplesProjected] += keys.len() as u64;
    let keys = &*keys;
    cols.fill(rule, frame, saved, counts, keys.len(), |i| {
        let k = keys[i];
        let (prog, src, shard) = ((k >> 96) as u32, (k >> 88) as u8, (k >> 72) as u16);
        let (stroke, tuple) = ((k >> 32) as u32, k as u32);
        let shard = &rule.sources[usize::from(src)].shards[usize::from(shard)];
        let (fact, tiebreak) = if rule.stroke_rows {
            let f = shard.view.feature(stroke);
            (f.fact, f.tiebreak)
        } else {
            (0.0, 0)
        };
        let row = StoreRow {
            columns: &shard.columns,
            row: tuple,
            fact,
            tiebreak,
        };
        (prog, NONE, row)
    });
}

// One feature per run of a chain's ranges with equal shown rows, clipped then snapped; a hidden run is a gap.
fn spans(
    rule: &Rule<'_>,
    square: GridRect,
    grid: &TileGrid,
    s: &mut UnitScratch,
    counts: &mut Counts,
) {
    let UnitScratch {
        line, feats, cols, ..
    } = s;
    let LineScratch {
        chains,
        metas,
        bounds,
        tuples,
        span,
        out,
        rows,
        ..
    } = line;
    for m in metas.iter() {
        let view = &rule.sources[usize::from(m.src)].shards[usize::from(m.shard)].view;
        let ranges = view.ranges(m.row);
        let stroke = if rule.stroke_rows { m.row } else { 0 };
        let key = |j: u32| {
            let t = row_key(m.prog, m.src, m.shard, stroke, ranges[j as usize].tuple);
            tuples.binary_search(&t).unwrap_or(0) as u32
        };
        let xy = &chains.xy[m.xy.start as usize..m.xy.end as usize];
        let feature = view.feature(m.row);
        let feat = OutFeat {
            tiebreak: feature.tiebreak,
            id: feature.id().0,
            part: 0,
            prog: m.prog,
            saved: NONE,
            src: m.src,
            shard: m.shard,
            row: m.row,
        };
        let mut emit = |a: Bound, b: Bound, t: u32| {
            span.clear();
            span.push(a.p);
            let to = b.k as usize;
            let from = ((a.k + u32::from(a.exact)) as usize).min(to);
            for &q in xy[from..to].iter().chain([&b.p]) {
                if span.last() != Some(&q) {
                    span.push(q);
                }
            }
            let f = out.features.len();
            clip_lines(span, square, out);
            if out.features[f].is_empty() {
                out.features.pop();
            } else {
                feats.push(feat);
                rows.push(t);
            }
        };
        let mut start = Bound {
            range: m.first,
            k: 0,
            p: xy[0],
            exact: true,
        };
        let mut t = key(m.first);
        for &b in &bounds[m.bounds.start as usize..m.bounds.end as usize] {
            let next = key(b.range);
            if cols.same_span(next, t) {
                continue;
            }
            if cols.shown(t) {
                emit(start, b, t);
            }
            (start, t) = (b, next);
        }
        let k = xy.len() as u32 - 1;
        let end = Bound {
            range: 0,
            k,
            p: xy[k as usize],
            exact: true,
        };
        if cols.shown(t) {
            emit(start, end, t);
        }
    }
    snap_lines(out, grid);
    let mut w = 0;
    for i in 0..out.features.len() {
        if !out.features[i].is_empty() {
            out.features[w] = out.features[i].clone();
            feats[w] = feats[i];
            rows[w] = rows[i];
            w += 1;
        }
    }
    counts[Counter::LinesDroppedSnap] += (out.features.len() - w) as u64;
    out.features.truncate(w);
    feats.truncate(w);
    rows.truncate(w);
}
