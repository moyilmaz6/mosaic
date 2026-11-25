use std::cmp::Ordering;
use std::f64::consts::SQRT_2;

use kiln_core::{Counter, Counts, GridRect, GridXY};
use kiln_geom::Lines;

use crate::attrs::Columns;
use crate::unit::OutFeat;

const NO_LINK: u32 = u32::MAX;
// Side of the square cells, in extent units, that index segments for the ends that meet them.
const CELL: i32 = 64;

// One thread's buffers for joining a line unit's lines; nothing in them outlives a unit but capacity.
#[derive(Default)]
pub(crate) struct JoinScratch {
    // Per line: its feature; the lines in output order, then by index.
    feature: Vec<u32>,
    sorted: Vec<u32>,
    // A group's line ends: (point, line << 1 | end).
    points: Vec<(GridXY, u32)>,
    // Every joined line's segments by the cells their box within reach of an end covers: (cell, line, first vertex).
    cells: Vec<(u64, u32, u32)>,
    // Per line end (line << 1 | end): the end it joins, or NO_LINK.
    link: Vec<u32>,
    seen: Vec<bool>,
    // One chain: its lines, each with whether it runs forward.
    chain: Vec<(u32, bool)>,
    out: Lines,
    feats: Vec<OutFeat>,
    rows: Vec<u32>,
    // Per joined line: its length in px, then its group's root, total length and whether it leaves the square.
    length: Vec<f64>,
    root: Vec<u32>,
    total: Vec<f64>,
    open: Vec<bool>,
    // Per joined line: its own ends that meet a line or leave the square, plus other lines' ends on it.
    ties: Vec<u32>,
}

// Joins lines whose rows are equal in every column, the sort key included, where exactly two of their
// ends meet; then drops each joined line shorter than `min_px` that ties fewer than two things together
// (its ends meeting a line or `edge`, other lines' ends meeting it) or whose group is short and inside `edge`.
#[expect(clippy::too_many_arguments)]
pub(crate) fn join(
    min_px: f64,
    ids: bool,
    tolerance_px: f64,
    extent: u32,
    edge: GridRect,
    cols: &Columns,
    lines: &mut Lines,
    feats: &mut Vec<OutFeat>,
    rows: &mut Vec<u32>,
    j: &mut JoinScratch,
    counts: &mut Counts,
) {
    let n = lines.lines.len();
    j.feature.clear();
    for (f, r) in lines.features.iter().enumerate() {
        j.feature.extend(r.clone().map(|_| f as u32));
    }
    let row = |l: u32, feature: &[u32]| rows[feature[l as usize] as usize];
    let same = |a: u32, b: u32, feature: &[u32]| cols.cmp_all(row(a, feature), row(b, feature));
    j.sorted.clear();
    j.sorted.extend(0..n as u32);
    let (feature, sorted) = (&j.feature, &mut j.sorted);
    sorted.sort_unstable_by(|&a, &b| same(a, b, feature).then(a.cmp(&b)));
    j.link.clear();
    j.link.resize(2 * n, NO_LINK);
    j.seen.clear();
    j.seen.resize(n, false);
    j.out.clear();
    j.feats.clear();
    j.rows.clear();
    j.length.clear();
    let at = |e: u32| {
        let r = &lines.lines[(e >> 1) as usize];
        lines.xy[if e & 1 == 0 { r.start } else { r.end - 1 } as usize]
    };
    let mut start = 0;
    while start < n {
        let first = j.sorted[start];
        let len = j.sorted[start..]
            .iter()
            .position(|&l| same(l, first, &j.feature) != Ordering::Equal)
            .unwrap_or(n - start);
        let group = start..start + len;
        start += len;
        j.points.clear();
        for &l in &j.sorted[group.clone()] {
            j.points.extend([l << 1, l << 1 | 1].map(|e| (at(e), e)));
        }
        j.points.sort_unstable();
        for meet in j.points.chunk_by(|a, b| a.0 == b.0) {
            if let [(_, a), (_, b)] = *meet
                && a >> 1 != b >> 1
            {
                j.link[a as usize] = b;
                j.link[b as usize] = a;
            }
        }
        // Chains from a free end first, in group order; then the closed ones, each from its lowest line.
        for closed in [false, true] {
            for gi in group.clone() {
                let l = j.sorted[gi];
                let head_free = j.link[(l << 1) as usize] == NO_LINK;
                let free = head_free || j.link[(l << 1 | 1) as usize] == NO_LINK;
                if j.seen[l as usize] || (!closed && !free) {
                    continue;
                }
                walk(l, head_free || closed, j);
                emit(extent, ids, lines, feats, rows, j, counts);
            }
        }
    }
    if min_px > 0.0 {
        let reach = tolerance_px * f64::from(extent) / 256.0 + SQRT_2;
        drop_isolated(min_px, reach, edge, j, counts);
    }
    std::mem::swap(lines, &mut j.out);
    std::mem::swap(feats, &mut j.feats);
    std::mem::swap(rows, &mut j.rows);
}

// The chain from line `l`, entered at its start when `forward`, through every joined end.
fn walk(l: u32, forward: bool, j: &mut JoinScratch) {
    j.chain.clear();
    let (mut l, mut forward) = (l, forward);
    loop {
        j.seen[l as usize] = true;
        j.chain.push((l, forward));
        let next = j.link[(l << 1 | u32::from(forward)) as usize];
        if next == NO_LINK || j.seen[(next >> 1) as usize] {
            break;
        }
        (l, forward) = (next >> 1, next & 1 == 0);
    }
}

// Appends the chain as one joined line and feature; with `ids`, the feature takes the chain's smallest id.
fn emit(
    extent: u32,
    ids: bool,
    lines: &Lines,
    feats: &[OutFeat],
    rows: &[u32],
    j: &mut JoinScratch,
    counts: &mut Counts,
) {
    let x0 = j.out.xy.len();
    for &(l, forward) in &j.chain {
        let r = lines.lines[l as usize].clone();
        let xy = &lines.xy[r.start as usize..r.end as usize];
        let skip = usize::from(j.out.xy.len() > x0);
        if forward {
            j.out.xy.extend(&xy[skip..]);
        } else {
            j.out.xy.extend(xy.iter().rev().skip(skip));
        }
    }
    let length: f64 = j.out.xy[x0..]
        .windows(2)
        .map(|w| f64::from(w[1].x - w[0].x).hypot(f64::from(w[1].y - w[0].y)))
        .sum();
    counts[Counter::LinesJoined] += j.chain.len() as u64 - 1;
    let by_order = |f: &OutFeat| (f.tiebreak, f.id, f.src, f.shard, f.row);
    let f = j
        .chain
        .iter()
        .map(|&(l, _)| j.feature[l as usize] as usize)
        .min_by_key(|&f| by_order(&feats[f]))
        .expect("a chain has a line");
    let line = j.out.lines.len() as u32;
    j.out.lines.push(x0 as u32..j.out.xy.len() as u32);
    j.out.features.push(line..line + 1);
    let smallest = j
        .chain
        .iter()
        .map(|&(l, _)| feats[j.feature[l as usize] as usize].id)
        .min()
        .filter(|_| ids);
    j.feats.push(OutFeat {
        id: smallest.unwrap_or(feats[f].id),
        ..feats[f]
    });
    j.rows.push(rows[f]);
    j.length.push(length * 256.0 / f64::from(extent));
}

// An end within `reach` extent units of a line meets it.
fn drop_isolated(
    min_px: f64,
    reach: f64,
    edge: GridRect,
    j: &mut JoinScratch,
    counts: &mut Counts,
) {
    let n = j.out.lines.len();
    let JoinScratch {
        cells,
        out,
        feats,
        rows,
        length,
        root,
        total,
        open,
        ties,
        ..
    } = j;
    let cell = |x: i32, y: i32| {
        let (cx, cy) = (
            (x - edge.min_x).div_euclid(CELL),
            (y - edge.min_y).div_euclid(CELL),
        );
        u64::from(cx as u32) << 32 | u64::from(cy as u32)
    };
    let r = reach.ceil() as i32;
    cells.clear();
    for (l, span) in out.lines.iter().enumerate() {
        for i in span.start..span.end - 1 {
            let (a, b) = (out.xy[i as usize], out.xy[i as usize + 1]);
            let (x0, x1) = (
                (a.x.min(b.x) - r - edge.min_x).div_euclid(CELL),
                (a.x.max(b.x) + r - edge.min_x).div_euclid(CELL),
            );
            let (y0, y1) = (
                (a.y.min(b.y) - r - edge.min_y).div_euclid(CELL),
                (a.y.max(b.y) + r - edge.min_y).div_euclid(CELL),
            );
            for cx in x0..=x1 {
                for cy in y0..=y1 {
                    cells.push((
                        u64::from(cx as u32) << 32 | u64::from(cy as u32),
                        l as u32,
                        i,
                    ));
                }
            }
        }
    }
    cells.sort_unstable();
    let outside = |p: GridXY| {
        p.x <= edge.min_x || p.y <= edge.min_y || p.x >= edge.max_x || p.y >= edge.max_y
    };
    root.clear();
    root.extend(0..n as u32);
    ties.clear();
    ties.resize(n, 0);
    for (l, span) in out.lines.iter().enumerate() {
        for p in [out.xy[span.start as usize], out.xy[span.end as usize - 1]] {
            let k = cell(p.x, p.y);
            let from = cells.partition_point(|c| c.0 < k);
            let mut on = outside(p);
            let mut last = None;
            // A cell's entries run by line, so each line this end meets is counted once.
            for &(_, other, i) in cells[from..].iter().take_while(|c| c.0 == k) {
                if other != l as u32
                    && last != Some(other)
                    && distance(p, out.xy[i as usize], out.xy[i as usize + 1]) <= reach
                {
                    unite(root, l as u32, other);
                    ties[other as usize] += 1;
                    last = Some(other);
                    on = true;
                }
            }
            ties[l] += u32::from(on);
        }
    }
    total.clear();
    total.resize(n, 0.0);
    open.clear();
    open.resize(n, false);
    for (l, r) in out.lines.iter().enumerate() {
        let g = find(root, l as u32) as usize;
        total[g] += length[l];
        open[g] |= [out.xy[r.start as usize], out.xy[r.end as usize - 1]]
            .into_iter()
            .any(outside);
    }
    let keep = |l: usize, root: &mut Vec<u32>| {
        let g = find(root, l as u32) as usize;
        length[l] >= min_px || (ties[l] >= 2 && (open[g] || total[g] >= min_px))
    };
    let (mut w, mut wx) = (0, 0);
    for l in 0..n {
        if !keep(l, root) {
            counts[Counter::LinesDroppedShort] += 1;
            continue;
        }
        let r = out.lines[l].clone();
        let at = wx as u32;
        out.xy.copy_within(r.start as usize..r.end as usize, wx);
        wx += (r.end - r.start) as usize;
        out.lines[w] = at..wx as u32;
        out.features[w] = w as u32..w as u32 + 1;
        feats[w] = feats[l];
        rows[w] = rows[l];
        w += 1;
    }
    out.xy.truncate(wx);
    out.lines.truncate(w);
    out.features.truncate(w);
    feats.truncate(w);
    rows.truncate(w);
}

fn distance(p: GridXY, a: GridXY, b: GridXY) -> f64 {
    let (dx, dy) = (f64::from(b.x - a.x), f64::from(b.y - a.y));
    let (px, py) = (f64::from(p.x - a.x), f64::from(p.y - a.y));
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        ((px * dx + py * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (px - t * dx).hypot(py - t * dy)
}

fn find(root: &mut [u32], mut x: u32) -> u32 {
    while root[x as usize] != x {
        root[x as usize] = root[root[x as usize] as usize];
        x = root[x as usize];
    }
    x
}

// Unions by the lower root, so the groups do not depend on the order of unions.
fn unite(root: &mut [u32], a: u32, b: u32) {
    let (a, b) = (find(root, a), find(root, b));
    let (lo, hi) = (a.min(b), a.max(b));
    root[hi as usize] = lo;
}
