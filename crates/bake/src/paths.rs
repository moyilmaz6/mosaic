use std::collections::HashMap;
use std::sync::Arc;

use kiln_core::{Counter, Counts, DatasetId, GRID_SHIFT, GridXY, Node};
use kiln_geom::TileGrid;
use kiln_store::ShardView;
use rayon::prelude::*;
use tessera::Tile;

use crate::BakeError;
use crate::attrs::{Columns, mix64};
use crate::bind::BoundProfile;
use crate::clock::Phase;
use crate::labels::{LabelScratch, Offer, emit, on_tile};
use crate::line::{Seen, fill_rows, gather, row_key};
use crate::rule::{Anchors, EXTENT, LayerOut, Rule};
use crate::unit::{Unit, UnitScratch, tile_frame};
use crate::window::Window;

// Per stroke row of one shard: the along at each of its range starts, then at its last vertex; read from
// every piece of the shard once, so that a run's ends are the same from every tile.
#[derive(Default)]
pub(crate) struct Alongs {
    shard: u32,
    first: Vec<u32>,
    along: Vec<u32>,
}

impl Alongs {
    fn of(shard: u32, view: &ShardView<'_>) -> Alongs {
        let rows = view.features().len();
        let mut first = Vec::with_capacity(rows + 1);
        let mut total = 0u32;
        for row in 0..rows as u32 {
            first.push(total);
            total += view.ranges(row).len() as u32 + 1;
        }
        first.push(total);
        let mut along = vec![0u32; total as usize];
        for i in 0..view.cell_keys().len() {
            let cell = view.cell(i);
            if cell.along.is_empty() {
                continue;
            }
            for (k, p) in cell.pieces.iter().enumerate() {
                let v = cell.vertices(k);
                let (l, r) = (v.start + usize::from(p.left), v.end - usize::from(p.right));
                if l >= r {
                    continue;
                }
                let ranges = view.ranges(p.feature);
                let at = first[p.feature as usize] as usize;
                let (lo, hi) = (p.offset, p.offset + (r - l) as u32);
                let j0 = ranges.partition_point(|x| x.start < lo);
                for (j, x) in ranges.iter().enumerate().skip(j0) {
                    if x.start >= hi {
                        break;
                    }
                    along[at + j] = cell.along[l + (x.start - lo) as usize];
                }
                let end = &mut along[at + ranges.len()];
                *end = (*end).max(cell.along[r - 1]);
            }
        }
        Alongs {
            shard,
            first,
            along,
        }
    }

    fn row(&self, row: u32) -> &[u32] {
        let r = row as usize;
        &self.along[self.first[r] as usize..self.first[r + 1] as usize]
    }

    fn stroke(&self, row: u32) -> u64 {
        mix64(u64::from(self.shard) << 32 | u64::from(row))
    }
}

// Before the first tile: the alongs of every shard a label layer from lines reads.
pub(crate) fn find(rules: &mut BoundProfile<'_>) {
    let anchored = |r: &Rule<'_>| r.label.is_some_and(|l| l.anchors.is_some());
    let mut wanted: Vec<(DatasetId, usize, ShardView<'_>)> = Vec::new();
    for rule in rules.zooms.iter().flatten().filter(|r| anchored(r)) {
        for src in &rule.sources {
            for (k, sh) in src.shards.iter().enumerate() {
                if !wanted.iter().any(|w| (w.0, w.1) == (src.ds, k)) {
                    wanted.push((src.ds, k, sh.view));
                }
            }
        }
    }
    wanted.sort_unstable_by_key(|w| (w.0, w.1));
    let built: HashMap<(DatasetId, usize), Arc<Alongs>> = wanted
        .into_par_iter()
        .enumerate()
        .map(|(i, (ds, k, view))| ((ds, k), Arc::new(Alongs::of(i as u32, &view))))
        .collect();
    for rule in rules.zooms.iter_mut().flatten().filter(|r| anchored(r)) {
        for src in &mut rule.sources {
            for (k, sh) in src.shards.iter_mut().enumerate() {
                sh.alongs = Arc::clone(&built[&(src.ds, k)]);
            }
        }
    }
}

// One thread's buffers for path units.
#[derive(Default)]
pub(crate) struct PathScratch {
    keys: Vec<u128>,
    walks: Walks,
}

#[derive(Default)]
struct Walks {
    back: Vec<[f64; 2]>,
    ahead: Vec<[f64; 2]>,
}

// A label layer's candidates along lines: per run of a stroke (a stretch whose outputs are all equal) an anchor
// at its middle and at every multiple of the zoom's spacing at least half a spacing from it, owned by the tile
// that holds it, half-open.
#[expect(clippy::too_many_arguments)]
pub(crate) fn unit(
    rule: &Rule<'_>,
    layer: &LayerOut,
    languages: &[String],
    tile: Node,
    window: &Window<'_>,
    s: &mut UnitScratch,
    counts: &mut Counts,
    out: &mut Tile,
) -> Result<Unit, BakeError> {
    if !gather(rule, tile, window, s, counts) {
        return Ok(Unit::Empty);
    }
    let anchors = rule
        .label
        .and_then(|l| l.anchors)
        .expect("a path rule has anchors");
    s.clock.to(Phase::Attributes);
    let UnitScratch {
        line,
        cols,
        frame,
        saved,
        label,
        paths,
        clock,
        ..
    } = s;
    paths.keys.clear();
    for c in line.seen() {
        let shard = &rule.sources[usize::from(c.src)].shards[usize::from(c.shard)];
        let stroke = if rule.stroke_rows { c.row } else { 0 };
        paths.keys.extend(
            (shard.view.ranges(c.row).iter())
                .map(|r| row_key(c.prog, c.src, c.shard, stroke, r.tuple)),
        );
    }
    paths.keys.sort_unstable();
    paths.keys.dedup();
    fill_rows(rule, cols, frame, saved, counts, &paths.keys);
    clock.to(Phase::Lines);
    let unit = Paths {
        rule,
        anchors,
        grid: TileGrid::new(tile, tile_frame(tile), EXTENT),
        side: 1i64 << (32 - GRID_SHIFT - u32::from(tile.z)),
        cols,
    };
    label.offers.clear();
    label.path.clear();
    for c in line.seen() {
        unit.chain(&c, &paths.keys, &mut paths.walks, label, counts);
    }
    clock.to(Phase::Points);
    emit(rule, layer, languages, tile, cols, label, counts, out)
}

struct Paths<'a, 's> {
    rule: &'a Rule<'s>,
    anchors: Anchors,
    grid: TileGrid,
    side: i64,
    cols: &'a Columns,
}

impl Paths<'_, '_> {
    // The offers of one kept chain: the anchors of its stroke's runs that lie on it and in the tile.
    fn chain(
        &self,
        c: &Seen<'_>,
        keys: &[u128],
        w: &mut Walks,
        label: &mut LabelScratch,
        counts: &mut Counts,
    ) {
        let rule = self.rule;
        let shard = &rule.sources[usize::from(c.src)].shards[usize::from(c.shard)];
        let ranges = shard.view.ranges(c.row);
        let alongs = shard.alongs.row(c.row);
        if ranges.is_empty() || alongs.len() != ranges.len() + 1 {
            return;
        }
        let stroke = if rule.stroke_rows { c.row } else { 0 };
        let row_of = |j: usize| {
            let key = row_key(c.prog, c.src, c.shard, stroke, ranges[j].tuple);
            keys.binary_search(&key)
                .expect("every range of a seen stroke is projected") as u32
        };
        let cols = self.cols;
        let rank = cols.sort_column();
        let same = |a: u32, b: u32| {
            a == b
                || (cols.shown(a) == cols.shown(b)
                    && cols.cmp_rows(a, b).is_eq()
                    && cols.get(rank, a) == cols.get(rank, b))
        };
        let (lo, hi) = (u64::from(c.along[0]), u64::from(c.along[c.along.len() - 1]));
        let stroke_id = shard.alongs.stroke(c.row);
        let every = self.anchors.every;
        let mut j = 0;
        while j < ranges.len() {
            let row = row_of(j);
            let mut e = j + 1;
            while e < ranges.len() && same(row, row_of(e)) {
                e += 1;
            }
            let (a0, a1) = (u64::from(alongs[j]), u64::from(alongs[e]));
            j = e;
            if !cols.shown(row) || a1 <= a0 || a1 <= lo || a0 > hi {
                continue;
            }
            let mid = a0 + (a1 - a0) / 2;
            let from = a0.max(lo).div_ceil(every);
            let multiples = (from..)
                .map(|k| k * every)
                .take_while(|&a| a < a1 && a <= hi)
                .filter(|&a| 2 * a.abs_diff(mid) >= every);
            for at in std::iter::once(mid).chain(multiples) {
                self.offer(c, row, stroke_id, at, [a0, a1], w, label, counts);
            }
        }
    }

    // The candidate anchored at along `at` of the chain, when the chain holds it inside the tile.
    #[expect(clippy::too_many_arguments)]
    fn offer(
        &self,
        c: &Seen<'_>,
        row: u32,
        stroke_id: u64,
        at: u64,
        run: [u64; 2],
        w: &mut Walks,
        label: &mut LabelScratch,
        counts: &mut Counts,
    ) {
        let (xy, al) = (c.xy, c.along);
        let k = al.partition_point(|&a| u64::from(a) < at);
        if k == al.len() {
            return;
        }
        let exact = u64::from(al[k]) == at;
        let anchor = if exact {
            xy[k]
        } else if k == 0 {
            return;
        } else {
            between(xy[k - 1], xy[k], [al[k - 1], al[k]].map(u64::from), at)
        };
        if !((0..self.side).contains(&i64::from(anchor.x))
            && (0..self.side).contains(&i64::from(anchor.y)))
        {
            return;
        }
        let snapped = on_tile(self.grid.point(anchor));
        let start = label.path.len() as u32;
        if self.anchors.path {
            let a = [f64::from(anchor.x), f64::from(anchor.y)];
            let reach = self.anchors.reach;
            walk(
                xy,
                al,
                (a, at),
                k.checked_sub(1),
                false,
                run[0],
                reach,
                &mut w.back,
            );
            let next = if exact { k + 1 } else { k };
            walk(
                xy,
                al,
                (a, at),
                Some(next),
                true,
                run[1],
                reach,
                &mut w.ahead,
            );
            let back = w.back.iter().rev().map(|&q| self.tile_point(q));
            let ahead = w.ahead.iter().map(|&q| self.tile_point(q));
            let path = &mut label.path;
            for q in back.chain([snapped]).chain(ahead) {
                if path.len() as u32 == start || path.last() != Some(&q) {
                    path.push(q);
                }
            }
            let n = path.len() as u32 - start;
            let off = path[start as usize..].iter().any(|q| q[0] == i16::MIN);
            if n < 2 || n > u32::from(u16::MAX) || off {
                path.truncate(start as usize);
                counts[Counter::LinesDroppedSnap] += 1;
                return;
            }
        }
        label.offers.push(Offer {
            row,
            id: mix64(stroke_id ^ mix64(at)),
            at: anchor,
            on_tile: snapped,
            path: start..label.path.len() as u32,
            view: 0,
        });
    }

    // A path point on the tile grid; i16::MIN marks one that does not fit.
    fn tile_point(&self, q: [f64; 2]) -> [i16; 2] {
        let g = self.grid.point(GridXY {
            x: q[0].round() as i32,
            y: q[1].round() as i32,
        });
        match (i16::try_from(g.x), i16::try_from(g.y)) {
            (Ok(x), Ok(y)) if x != i16::MIN => [x, y],
            _ => [i16::MIN; 2],
        }
    }
}

// The point at along `at` on the segment from `a` to `b`, whose alongs bracket it, in whole grid steps.
fn between(a: GridXY, b: GridXY, along: [u64; 2], at: u64) -> GridXY {
    let (n, d) = ((at - along[0]) as i64, (along[1] - along[0]) as i64);
    let axis = |u: i32, v: i32| u + (i64::from(v - u) * n).div_euclid(d) as i32;
    GridXY {
        x: axis(a.x, b.x),
        y: axis(a.y, b.y),
    }
}

// The kept vertices from the anchor along the chain, forward or back, until `reach` grid steps of path, the
// run's end at along `bound`, or the chain's end; the last point is where it stops.
#[expect(clippy::too_many_arguments)]
fn walk(
    xy: &[GridXY],
    al: &[u32],
    (mut cur, mut at): ([f64; 2], u64),
    next: Option<usize>,
    forward: bool,
    bound: u64,
    reach: f64,
    out: &mut Vec<[f64; 2]>,
) {
    out.clear();
    let mut left = reach;
    let mut next = next;
    while let Some(i) = next.filter(|&i| i < xy.len()) {
        let t = [f64::from(xy[i].x), f64::from(xy[i].y)];
        let ta = u64::from(al[i]);
        let past = if forward { ta >= bound } else { ta <= bound };
        let by_bound = past.then(|| match ta.abs_diff(at) {
            0 => 0.0,
            span => bound.abs_diff(at).min(span) as f64 / span as f64,
        });
        let d = ((t[0] - cur[0]).powi(2) + (t[1] - cur[1]).powi(2)).sqrt();
        let by_reach = (d >= left && d > 0.0).then(|| left / d);
        let stop = match (by_bound, by_reach) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        if let Some(f) = stop {
            if f > 0.0 {
                out.push([cur[0] + (t[0] - cur[0]) * f, cur[1] + (t[1] - cur[1]) * f]);
            }
            return;
        }
        out.push(t);
        left -= d;
        (cur, at) = (t, ta);
        next = if forward {
            Some(i + 1)
        } else {
            i.checked_sub(1)
        };
    }
}
