use kiln_core::{GRID_STEPS, Node, Pos};

use crate::strokes;

#[derive(Default)]
pub(crate) struct JoinScratch {
    crossings: Vec<(f64, Pos)>,
    owners: Vec<Option<u32>>,
    lengths: Vec<f64>,
}

#[derive(Default)]
pub(crate) struct JoinPieces {
    pub(super) xy: Vec<Pos>,
    pub(super) pieces: Vec<JoinPiece>,
}

pub(super) struct JoinPiece {
    pub(super) vertices: std::ops::Range<usize>,
    pub(super) join: u32,
    pub(super) window: [f64; 2],
}

pub(super) fn cut_at_joins(
    xy: &[Pos],
    level: u8,
    scratch: &mut JoinScratch,
    out: &mut JoinPieces,
) -> Option<u32> {
    let cell = |p: Pos| Node::at(level, p.into()).hilbert() as u32;
    let (lo, hi) = xy.iter().fold(([u32::MAX; 2], [0; 2]), |(lo, hi), p| {
        (
            [lo[0].min(p[0]), lo[1].min(p[1])],
            [hi[0].max(p[0]), hi[1].max(p[1])],
        )
    });
    if Node::at(level, lo.into()) == Node::at(level, hi.into()) {
        return Some(cell(lo));
    }
    let side = GRID_STEPS >> level;
    let JoinScratch {
        crossings,
        owners,
        lengths,
    } = scratch;
    out.xy.clear();
    out.pieces.clear();
    out.xy.push(xy[0]);
    for w in xy.windows(2) {
        let (a, b) = (w[0], w[1]);
        crossings.clear();
        for axis in 0..2 {
            let other = 1 - axis;
            let (from, to) = (a[axis].min(b[axis]), a[axis].max(b[axis]));
            let along = f64::from(b[axis]) - f64::from(a[axis]);
            let across = f64::from(b[other]) - f64::from(a[other]);
            let mut border = (from / side + 1) * side;
            while border < to {
                let t = (f64::from(border) - f64::from(a[axis])) / along;
                let mut p = [0; 2];
                p[axis] = border;
                p[other] = (f64::from(a[other]) + t * across).round_ties_even() as u32;
                crossings.push((t, p));
                border += side;
            }
        }
        crossings.sort_by(|x, y| x.0.total_cmp(&y.0));
        for &(_, p) in crossings.iter() {
            if out.xy.last() != Some(&p) && p != b {
                out.xy.push(p);
            }
        }
        out.xy.push(b);
    }
    owners.clear();
    owners.extend(out.xy.windows(2).map(|w| {
        let (p, q) = (w[0], w[1]);
        (p != q).then(|| cell([(p[0] + q[0]) / 2, (p[1] + q[1]) / 2]))
    }));
    let mut owner = owners.iter().flatten().copied().next()?;
    let mut start = 0;
    for i in 0..=owners.len() {
        let next = owners.get(i).map(|o| o.unwrap_or(owner));
        if next != Some(owner) {
            out.pieces.push(JoinPiece {
                vertices: start..i + 1,
                join: owner,
                window: [0.0; 2],
            });
            start = i;
        }
        if let Some(o) = next {
            owner = o;
        }
    }
    let mut at = 0.0;
    for p in &mut out.pieces {
        strokes::weighted_lengths(&out.xy[p.vertices.clone()], lengths);
        let from = at;
        at += lengths.iter().sum::<f64>();
        p.window = [from, at];
    }
    for p in &mut out.pieces {
        p.window = p.window.map(|m| m / at);
    }
    None
}
