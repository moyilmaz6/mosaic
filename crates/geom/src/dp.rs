use std::ops::Mul;

use kiln_core::{KeepZoom, Pos, world_per_px};
use kiln_math as math;

// Pins (junctions, line ends, ring anchors) are present whenever their part is.
const ANCHOR: KeepZoom = KeepZoom::MIN;

#[derive(Clone, Debug, Default)]
pub struct DpScratch {
    anchors: Vec<u32>,
    seq: Vec<u32>,
    pts: Vec<Pos>,
    stack: Vec<(u32, u32, f64)>,
}

// Appends one keep-zoom per vertex (pins MIN, stretches canonical, ring rule without anchors); exact where present at `store`, else maybe NEVER.
pub fn dp_keep(
    xy: &[Pos],
    closed: bool,
    anchors: &[u32],
    finest_tol_px: f64,
    store: KeepZoom,
    s: &mut DpScratch,
    out: &mut Vec<KeepZoom>,
) {
    let n = xy.len();
    let base = out.len();
    out.resize(base + n, KeepZoom::NEVER);
    if n == 0 {
        return;
    }
    let keep = &mut out[base..];

    let pins = &mut s.anchors;
    pins.clear();
    pins.extend_from_slice(anchors);
    if closed {
        if pins.is_empty() {
            pins.push((0..n).min_by_key(|&i| xy[i]).unwrap_or(0) as u32);
        }
        if let [a] = pins[..] {
            let a = xy[a as usize];
            let far = (0..n)
                .max_by(|&i, &j| {
                    dist2(a, xy[i])
                        .cmp(&dist2(a, xy[j]))
                        .then(xy[j].cmp(&xy[i]))
                        .then(j.cmp(&i))
                })
                .unwrap_or(0);
            pins.push(far as u32);
        }
    } else {
        pins.extend([0, n as u32 - 1]);
    }
    pins.sort_unstable();
    pins.dedup();
    for &p in pins.iter() {
        keep[p as usize] = ANCHOR;
    }

    let wide = {
        let (lo, hi) = xy.iter().fold(([u32::MAX; 2], [0; 2]), |(lo, hi), p| {
            (
                [lo[0].min(p[0]), lo[1].min(p[1])],
                [hi[0].max(p[0]), hi[1].max(p[1])],
            )
        });
        hi[0] - lo[0] >= 1 << 15 || hi[1] - lo[1] >= 1 << 15
    };
    let tol0 = finest_tol_px * world_per_px(0);
    let stretches = if closed { pins.len() } else { pins.len() - 1 };
    for t in 0..stretches {
        let from = pins[t] as usize;
        let to = pins
            .get(t + 1)
            .map_or(pins[0] as usize + n, |&p| p as usize);
        s.seq.clear();
        s.seq.extend((from..=to).map(|i| (i % n) as u32));
        let at = |i: &u32| xy[*i as usize];
        if s.seq.iter().rev().map(at).lt(s.seq.iter().map(at)) {
            s.seq.reverse();
        }
        s.pts.clear();
        s.pts.extend(s.seq.iter().map(at));
        let last = s.seq.len() as u32 - 1;
        // A stretch that closes on itself pins its farthest point, as a ring with one pin does.
        let closes = s.pts[0] == s.pts[last as usize];
        s.stack.push((0, last, f64::INFINITY));
        while let Some((lo, hi, parent)) = s.stack.pop() {
            let span = &s.pts[lo as usize..=hi as usize];
            let found = if wide {
                farthest::<u128>(span)
            } else {
                farthest::<u64>(span)
            };
            let Some((best, d)) = found else {
                continue;
            };
            let best = lo + best as u32;
            let (k, importance) = if closes && (lo, hi) == (0, last) {
                (ANCHOR, f64::INFINITY)
            } else {
                let importance = d.min(parent);
                (
                    KeepZoom::from_zoom(math::log2(tol0 / importance)),
                    importance,
                )
            };
            keep[s.seq[best as usize] as usize] = k;
            if k.present(store) {
                s.stack
                    .extend([(lo, best, importance), (best, hi, importance)]);
            }
        }
    }
}

#[inline]
fn dist2(a: Pos, b: Pos) -> u64 {
    let dx = u64::from(a[0].abs_diff(b[0]));
    let dy = u64::from(a[1].abs_diff(b[1]));
    dx * dx + dy * dy
}

trait Key: Copy + Ord + From<u64> + Mul<Output = Self> {
    fn to_f64(self) -> f64;
}

impl Key for u64 {
    fn to_f64(self) -> f64 {
        self as f64
    }
}

impl Key for u128 {
    fn to_f64(self) -> f64 {
        self as f64
    }
}

// Interior vertex of `pts` farthest from the segment between its ends, ties to the smaller
// coordinate; its position and distance in world units.
fn farthest<K: Key>(pts: &[Pos]) -> Option<(usize, f64)> {
    let g = |p: Pos| [i64::from(p[0]), i64::from(p[1])];
    let (a, b) = (g(*pts.first()?), g(*pts.last()?));
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    let scale = K::from(len2.max(1) as u64);
    let end2 = |p: [i64; 2], e: [i64; 2]| {
        let (ex, ey) = (p[0] - e[0], p[1] - e[1]);
        K::from((ex * ex + ey * ey) as u64) * scale
    };
    // Squared distance to the segment, times len2: exact on the 2^28 grid.
    let key = |p: [i64; 2]| {
        let (px, py) = (p[0] - a[0], p[1] - a[1]);
        let dot = px * dx + py * dy;
        if dot <= 0 || len2 == 0 {
            end2(p, a)
        } else if dot >= len2 {
            end2(p, b)
        } else {
            let cross = K::from((px * dy - py * dx).unsigned_abs());
            cross * cross
        }
    };
    let mut best: Option<(usize, K)> = None;
    for (pos, &p) in pts.iter().enumerate().take(pts.len() - 1).skip(1) {
        let k = key(g(p));
        if best.is_none_or(|(bp, bk)| k > bk || (k == bk && p < pts[bp])) {
            best = Some((pos, k));
        }
    }
    best.map(|(pos, k)| (pos, (k.to_f64() / scale.to_f64()).sqrt() * 16.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    // Neighbours must keep identical points on a shared border, or tiles crack.
    #[test]
    fn a_stretch_and_its_reverse_keep_the_same_points() {
        const U: u32 = 1 << 16;
        // Mirror-image bumps give equal distances, so the tie rule decides.
        let shape = [
            (0, 0),
            (40, 50),
            (80, 0),
            (120, 20),
            (160, 0),
            (200, 50),
            (240, 0),
        ];
        let forward: Vec<Pos> = shape.iter().map(|&(x, y)| [x * U, y * U]).collect();
        let reverse: Vec<Pos> = forward.iter().rev().copied().collect();
        let n = forward.len();
        let mut s = DpScratch::default();
        for anchors in [&[][..], &[3][..], &[2, 4][..]] {
            let back: Vec<u32> = anchors.iter().rev().map(|&a| (n - 1) as u32 - a).collect();
            let (mut a, mut b) = (Vec::new(), Vec::new());
            dp_keep(&forward, false, anchors, 0.1, KeepZoom::MAX, &mut s, &mut a);
            dp_keep(&reverse, false, &back, 0.1, KeepZoom::MAX, &mut s, &mut b);
            b.reverse();
            assert_eq!(a, b, "anchors {anchors:?}");
            assert!(a.iter().any(|&k| k != a[1]), "keep zooms are not all equal");
        }
    }
}
