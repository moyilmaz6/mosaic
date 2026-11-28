use std::ops::Range;

use kiln_core::{Counter, Counts, Frame, GridRect, GridXY, Node, Pos, along_steps};
use kiln_expr::{Frame as ExprFrame, Saved};
use kiln_geom::{Chains, Lines, TileGrid, clip_line, split_cells};
use kiln_store::{BLOCK, RangeRow};
use tessera::{END_CUT, END_FIRST, END_LAST, Layer, LineLayer, LinePoint, Tile};

use crate::BakeError;
use crate::attrs::Columns;
use crate::chain::{PieceRef, join_part};
use crate::clock::{Clock, Phase};
use crate::row::StoreRow;
use crate::rule::{EXTENT, LayerOut, NONE, Rule, ShardRule};
use crate::unit::{
    Probe, TILE_GRID, Unit, UnitScratch, cell_offset, cells_across, grow, read_region, scan_blocks,
    tile_frame,
};
use crate::window::{CELLS, CellBox, DatasetWindow, WinCell, Window};

// One thread's buffers for line units; nothing in them outlives a unit but capacity.
#[derive(Default)]
pub(crate) struct LineScratch {
    found: Vec<u32>,
    hits: Vec<Hit>,
    seq: Vec<Hit>,
    links: Vec<bool>,
    // Every kept chain of the unit in frame grid steps, and each vertex's stroke vertex index and along.
    chains: Chains,
    index: Vec<u32>,
    along: Vec<u32>,
    metas: Vec<ChainMeta>,
    bounds: Vec<Bound>,
    // `row_key`s of the ranges the chains show; sorted and distinct once gathered.
    tuples: Vec<u128>,
    drawn: Vec<Option<Drawn>>,
    out: Drawing,
}

#[derive(Default)]
pub(crate) struct Drawing {
    path: Vec<GridXY>,
    path_along: Vec<[u32; 2]>,
    clipped: Lines,
    lines: Vec<Drawn>,
    order: Vec<u32>,
    split: Vec<GridXY>,
    steps: Vec<u64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Drawn {
    pub level: i16,
    pub class: u8,
}

// One kept chain in frame grid steps: each vertex's along, and whether the stroke goes on before its first vertex and after its last.
#[derive(Clone, Copy)]
pub(crate) struct ChainRef<'a> {
    pub xy: &'a [GridXY],
    pub along: &'a [u32],
    pub goes_on: [bool; 2],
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
    goes_on: [bool; 2],
}

// Where range `range` starts on a chain: at its kept vertex k, or at parameter `on` of the kept segment ending at vertex k.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bound {
    pub range: u32,
    pub k: u32,
    pub on: Option<(i64, i64)>,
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
            keep: &c.view.keep[v.clone()],
            along: &c.view.along[v],
            left: usize::from(p.left),
            right: usize::from(p.right),
            offset: p.offset,
            ox,
            oy,
        }
    }
}

// One projected row: a class program over a range tuple, and the stroke when the rule reads it.
pub(crate) fn row_key(prog: u32, src: u8, shard: u16, stroke: u32, tuple: u32) -> u128 {
    u128::from(prog) << 96
        | u128::from(src) << 88
        | u128::from(shard) << 72
        | u128::from(stroke) << 32
        | u128::from(tuple)
}

pub(crate) fn unit(
    rule: &Rule<'_>,
    layer: &LayerOut,
    tile: Node,
    window: &Window<'_>,
    s: &mut UnitScratch,
    counts: &mut Counts,
    out: &mut Tile,
) -> Result<Unit, BakeError> {
    if !gather(rule, tile, window, s, counts) {
        return Ok(Unit::Empty);
    }
    s.clock.to(Phase::Attributes);
    project(rule, s, counts);
    drawn(rule, layer, tile, s)?;
    s.clock.to(Phase::Lines);
    let grid = TileGrid::new(tile, tile_frame(tile), EXTENT);
    spans(rule, &grid, &mut s.line, counts);
    let points = s.line.out.write(tile);
    if points.is_empty() {
        return Ok(Unit::Empty);
    }
    counts[Counter::FeaturesOut] += s.line.out.lines.len() as u64;
    counts[Counter::VerticesOut] += points.len() as u64;
    out.layers.push(Layer::Lines(LineLayer {
        layer: rule.layer,
        points,
    }));
    Ok(Unit::Data)
}

// The kept chains of the strokes whose pieces meet the tile grown by the rule's buffer, in frame grid
// steps; false when there are none.
pub(crate) fn gather(
    rule: &Rule<'_>,
    tile: Node,
    window: &Window<'_>,
    s: &mut UnitScratch,
    counts: &mut Counts,
) -> bool {
    let r = tile.rect();
    let frame = Frame {
        x: r.min_x,
        y: r.min_y,
    };
    let clip = grow(r, rule.buffer);
    let square = frame.rect(clip);
    let cells = CellBox::of(read_region(rule, clip));
    let l = &mut s.line;
    l.clear();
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
    !s.line.metas.is_empty()
}

// One kept chain of `gather`: its stroke, the stroke's class program, and each kept vertex's position and along.
pub(crate) struct Seen<'a> {
    pub src: u8,
    pub shard: u16,
    pub row: u32,
    pub prog: u32,
    pub xy: &'a [GridXY],
    pub along: &'a [u32],
}

impl LineScratch {
    pub(crate) fn seen(&self) -> impl Iterator<Item = Seen<'_>> {
        self.metas.iter().map(|m| {
            let span = m.xy.start as usize..m.xy.end as usize;
            Seen {
                src: m.src,
                shard: m.shard,
                row: m.row,
                prog: m.prog,
                xy: &self.chains.xy[span.clone()],
                along: &self.along[span],
            }
        })
    }

    fn clear(&mut self) {
        self.hits.clear();
        self.chains.clear();
        self.index.clear();
        self.along.clear();
        self.metas.clear();
        self.bounds.clear();
        self.tuples.clear();
        self.drawn.clear();
        self.out.clipped.clear();
        self.out.lines.clear();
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
        along,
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
        |i, _, a| {
            index.push(i);
            along.push(a);
        },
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
        let end = run[run.len() - 1].offset + run[run.len() - 1].count;
        let at = |v: u32| {
            let q = run.partition_point(|h| h.offset <= v).checked_sub(1)?;
            let h = Some(&run[q]).filter(|h| v < h.offset + h.count)?;
            let piece = sc.piece(h);
            Some(piece.at(piece.left + (v - h.offset) as usize))
        };
        let b0 = bounds.len() as u32;
        let j0 = locate(ranges, ix, xy, end, at, |b| {
            bounds.push(b);
            tuples.push(key(ranges[b.range as usize].tuple));
        });
        tuples.push(key(ranges[j0].tuple));
        let (head, tail) = (sc.piece(&run[0]), sc.piece(&run[run.len() - 1]));
        metas.push(ChainMeta {
            src: h0.src,
            shard: h0.shard,
            row: h0.row,
            prog,
            xy: span,
            bounds: b0..bounds.len() as u32,
            first: j0 as u32,
            goes_on: [head.left != 0, tail.right != 0],
        });
    }
}

// The range in effect at a chain's first vertex, and each later range start inside `end` located on the chain; `at` is a stroke vertex's position where the chain's pieces hold it.
pub(crate) fn locate(
    ranges: &[RangeRow],
    ix: &[u32],
    xy: &[GridXY],
    end: u32,
    at: impl Fn(u32) -> Option<GridXY>,
    mut found: impl FnMut(Bound),
) -> usize {
    // Range starts outside the run's inside vertices lie in pieces the unit does not read, whose
    // projections fall outside the square: they are absorbed at the chain's ends.
    let j0 = ranges.partition_point(|r| r.start <= ix[0]).max(1) - 1;
    let mut last: Option<Bound> = None;
    let mut k = 0;
    for (j, r) in ranges.iter().enumerate().skip(j0 + 1) {
        if r.start >= end {
            break;
        }
        k += ix[k..].partition_point(|&i| i < r.start);
        if k == 0 || k >= xy.len() {
            continue;
        }
        let on = if ix[k] == r.start {
            None
        } else {
            let Some(p) = at(r.start) else {
                continue;
            };
            let (n, d) = on_segment(p, xy[k - 1], xy[k]);
            let after = last.and_then(|p| {
                let (pn, pd) = p.on.filter(|_| p.k as usize == k)?;
                (i128::from(n) * i128::from(pd) < i128::from(pn) * i128::from(d))
                    .then_some((pn, pd))
            });
            Some(after.unwrap_or((n, d)))
        };
        let b = Bound {
            range: j as u32,
            k: k as u32,
            on,
        };
        found(b);
        last = Some(b);
    }
    j0
}

// Where the vertex at `p`, dropped by the keep filter, lies on the kept segment a-b over it: its parameter along the segment's longer axis, clamped to 0..=1.
fn on_segment(p: GridXY, a: GridXY, b: GridXY) -> (i64, i64) {
    let d = |u: i32, v: i32| i64::from(u) - i64::from(v);
    let (dx, dy) = (d(b.x, a.x), d(b.y, a.y));
    let (n, den) = if dx.abs() >= dy.abs() {
        (d(p.x, a.x), dx)
    } else {
        (d(p.y, a.y), dy)
    };
    if den == 0 {
        return (0, 1);
    }
    let (n, den) = if den < 0 { (-n, -den) } else { (n, den) };
    (n.clamp(0, den), den)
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
    fill_rows(rule, cols, frame, saved, counts, keys);
}

// The columns of rows `keys` (`row_key`s), row i being key i's.
pub(crate) fn fill_rows(
    rule: &Rule<'_>,
    cols: &mut Columns,
    frame: &mut ExprFrame,
    saved: &Saved,
    counts: &mut Counts,
    keys: &[u128],
) {
    cols.fill(rule, frame, saved, counts, keys.len(), |i| {
        let (prog, src, shard, stroke, tuple) = split_key(keys[i]);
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

pub(crate) fn split_key(k: u128) -> (u32, u8, u16, u32, u32) {
    (
        (k >> 96) as u32,
        (k >> 88) as u8,
        (k >> 72) as u16,
        (k >> 32) as u32,
        k as u32,
    )
}

fn drawn(
    rule: &Rule<'_>,
    layer: &LayerOut,
    tile: Node,
    s: &mut UnitScratch,
) -> Result<(), BakeError> {
    let UnitScratch { line, cols, .. } = s;
    line.drawn.clear();
    for (i, &key) in (0u32..).zip(&line.tuples) {
        if !cols.shown(i) {
            line.drawn.push(None);
            continue;
        }
        let name = || {
            cols.text(0, i)
                .map(|v| String::from_utf8_lossy(v).into_owned())
        };
        let class_error = |class: Option<String>| BakeError::Class {
            tile,
            layer: layer.name.clone(),
            class,
        };
        let bases = layer
            .views
            .as_ref()
            .map_or(layer.classes.len(), |v| v.bases);
        let base = cols
            .text(0, i)
            .and_then(|v| {
                layer.classes[..bases]
                    .iter()
                    .position(|c| c.as_bytes() == v)
            })
            .ok_or_else(|| class_error(name()))?;
        let class = match &layer.views {
            None => u8::try_from(base).ok(),
            Some(views) => {
                let (_, src, shard, _, tuple) = split_key(key);
                let shard = &rule.sources[usize::from(src)].shards[usize::from(shard)];
                views.class(base, shard.views[tuple as usize])
            }
        }
        .ok_or_else(|| class_error(name()))?;
        let level = cols.get(1, i).map_or(0, |v| v as i64);
        let level = i16::try_from(level).map_err(|_| BakeError::Level {
            tile,
            layer: layer.name.clone(),
            level,
        })?;
        line.drawn.push(Some(Drawn { level, class }));
    }
    Ok(())
}

// One line per run of a chain's ranges with equal shown rows, snapped then clipped; a hidden run is a gap.
fn spans(rule: &Rule<'_>, grid: &TileGrid, l: &mut LineScratch, counts: &mut Counts) {
    let LineScratch {
        chains,
        along,
        metas,
        bounds,
        tuples,
        drawn,
        out,
        ..
    } = l;
    for m in metas.iter() {
        let view = &rule.sources[usize::from(m.src)].shards[usize::from(m.shard)].view;
        let ranges = view.ranges(m.row);
        let stroke = if rule.stroke_rows { m.row } else { 0 };
        let key = |j: u32| {
            let t = row_key(m.prog, m.src, m.shard, stroke, ranges[j as usize].tuple);
            let i = tuples
                .binary_search(&t)
                .expect("`stroke` projects every range a chain shows");
            drawn[i]
        };
        let span = m.xy.start as usize..m.xy.end as usize;
        let chain = ChainRef {
            xy: &chains.xy[span.clone()],
            along: &along[span],
            goes_on: m.goes_on,
        };
        let starts = bounds[m.bounds.start as usize..m.bounds.end as usize]
            .iter()
            .map(|&b| (b, key(b.range)));
        out.chain(grid, chain, key(m.first), starts, counts);
    }
}

impl Drawing {
    // `first` is what the chain draws from its first vertex, each of `starts` what it draws from there on; None is hidden.
    pub(crate) fn chain(
        &mut self,
        grid: &TileGrid,
        c: ChainRef<'_>,
        first: Option<Drawn>,
        starts: impl IntoIterator<Item = (Bound, Option<Drawn>)>,
        counts: &mut Counts,
    ) {
        let mut start = Bound {
            range: 0,
            k: 0,
            on: None,
        };
        let (mut t, mut start_goes_on) = (first, c.goes_on[0]);
        for (b, next) in starts {
            if next == t {
                continue;
            }
            if let Some(d) = t {
                self.span(grid, c, [start, b], [start_goes_on, false], d, counts);
            }
            (start, t, start_goes_on) = (b, next, false);
        }
        let end = Bound {
            range: 0,
            k: c.xy.len() as u32 - 1,
            on: None,
        };
        if let Some(d) = t {
            self.span(
                grid,
                c,
                [start, end],
                [start_goes_on, c.goes_on[1]],
                d,
                counts,
            );
        }
    }

    fn span(
        &mut self,
        grid: &TileGrid,
        c: ChainRef<'_>,
        [a, b]: [Bound; 2],
        goes_on: [bool; 2],
        d: Drawn,
        counts: &mut Counts,
    ) {
        let Drawing {
            path,
            path_along,
            clipped,
            lines,
            ..
        } = self;
        path.clear();
        path_along.clear();
        let (from, to) = (a.k as usize - usize::from(a.on.is_some()), b.k as usize);
        for i in from..=to.max(from) {
            let q = grid.point(c.xy[i]);
            if path.last() == Some(&q) {
                if let Some(a) = path_along.last_mut() {
                    a[1] = c.along[i];
                }
            } else {
                path.push(q);
                path_along.push([c.along[i]; 2]);
            }
        }
        if path.len() < 2 {
            counts[Counter::LinesDroppedSnap] += 1;
            return;
        }
        let kept = |i: usize| grid.point(c.xy[i]) != grid.point(c.xy[i + 1]);
        let trim = [a.on.filter(|_| kept(from)), b.on.filter(|_| kept(to - 1))];
        let before = clipped.lines.len();
        clip_line(path, path_along, trim, TILE_GRID, goes_on, clipped);
        lines.extend((before..clipped.lines.len()).map(|_| d));
    }

    // The lines in tile order, each split at the shape cells with its along spread between its ends by drawn ground length.
    pub(crate) fn write(&mut self, tile: Node) -> Vec<LinePoint> {
        let Drawing {
            clipped,
            lines,
            order,
            split,
            steps,
            ..
        } = self;
        order.clear();
        order.extend(0..lines.len() as u32);
        order.sort_by_key(|&i| lines[i as usize]);
        let across = cells_across(tile.z);
        let pos = |p: GridXY| -> Pos {
            let world = |t: u32, v: i32| {
                let w =
                    (i64::from(t) << (32 - u32::from(tile.z))) + ((i64::from(v) << 19) >> tile.z);
                (w >> kiln_core::GRID_SHIFT).clamp(0, 1 << 28) as u32
            };
            [world(tile.x, p.x), world(tile.y, p.y)]
        };
        let mut points = Vec::new();
        for &i in order.iter() {
            let i = i as usize;
            let d = lines[i];
            let r = clipped.lines[i].start as usize..clipped.lines[i].end as usize;
            split_cells(&clipped.xy[r.clone()], across, EXTENT as i32, split);
            let (a0, a1) = (clipped.along[r.start], clipped.along[r.end - 1]);
            steps.clear();
            let mut total = 0u64;
            steps.push(0);
            for w in split.windows(2) {
                total += u64::from(along_steps(pos(w[0]), pos(w[1])));
                steps.push(total);
            }
            let [first_cut, last_cut] = clipped.cuts[i];
            let n = split.len();
            for (k, (p, &at)) in split.iter().zip(steps.iter()).enumerate() {
                let along = match k {
                    k if k == n - 1 => a1,
                    _ if total == 0 => a0,
                    _ => {
                        a0 + (u128::from(a1.saturating_sub(a0)) * u128::from(at)
                            / u128::from(total)) as u32
                    }
                };
                let end = match k {
                    0 => END_FIRST | if first_cut { END_CUT } else { 0 },
                    k if k == n - 1 => END_LAST | if last_cut { END_CUT } else { 0 },
                    _ => 0,
                };
                points.push(LinePoint {
                    at: [p.x as u16, p.y as u16],
                    along,
                    class: d.class,
                    end,
                    level: d.level,
                });
            }
        }
        points
    }
}
