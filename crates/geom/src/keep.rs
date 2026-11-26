use kiln_core::{KeepZoom, Pos, Simplify, world_per_px};

use crate::{dp, vw};

#[derive(Clone, Debug, Default)]
pub struct KeepScratch {
    pins: Vec<u32>,
    seq: Vec<u32>,
    pts: Vec<Pos>,
    keep: Vec<KeepZoom>,
    dp: dp::Scratch,
    vw: vw::Scratch,
}

// How a dataset is simplified: the method, the finest zoom's tolerance in px and the keep-zoom it is stored at.
#[derive(Clone, Copy, Debug)]
pub struct KeepRule {
    pub simplify: Simplify,
    pub finest_tol_px: f64,
    pub store: KeepZoom,
}

// Appends one keep-zoom per vertex: anchors and line ends MIN, the ring rule's pins ANCHOR, each stretch between pins
// simplified in its canonical direction; exact where present at `rule.store`, else maybe NEVER.
pub fn keep_zooms(
    rule: KeepRule,
    xy: &[Pos],
    closed: bool,
    anchors: &[u32],
    s: &mut KeepScratch,
    out: &mut Vec<KeepZoom>,
) {
    let n = xy.len();
    let base = out.len();
    out.resize(base + n, KeepZoom::NEVER);
    if n == 0 {
        return;
    }
    let keep = &mut out[base..];

    let pins = &mut s.pins;
    pins.clear();
    pins.extend_from_slice(anchors);
    if !closed {
        pins.extend([0, n as u32 - 1]);
    }
    for &p in pins.iter() {
        keep[p as usize] = KeepZoom::MIN;
    }
    if closed {
        if pins.is_empty() {
            pins.push((0..n).min_by_key(|&i| xy[i]).unwrap_or(0) as u32);
        }
        if let [a] = pins[..] {
            pins.push(farthest(xy, xy[a as usize], 0..n) as u32);
        }
        for &p in pins.iter() {
            keep[p as usize] = keep[p as usize].min(KeepZoom::ANCHOR);
        }
    }
    pins.sort_unstable();
    pins.dedup();

    let tol0 = rule.finest_tol_px * world_per_px(0);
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
        let last = s.pts.len() - 1;
        s.keep.clear();
        s.keep.resize(last + 1, KeepZoom::NEVER);
        let mut stretch = |lo: usize, hi: usize| {
            let (pts, k) = (&s.pts[lo..=hi], &mut s.keep[lo..=hi]);
            match rule.simplify {
                Simplify::Dp => dp::stretch(pts, tol0, rule.store, &mut s.dp, k),
                Simplify::Vw => vw::stretch(pts, tol0, &mut s.vw, k),
            }
        };
        // A stretch that closes on itself pins its farthest point, as a ring with one pin does.
        if s.pts[0] == s.pts[last] && last >= 2 {
            let far = farthest(&s.pts, s.pts[0], 1..last);
            stretch(0, far);
            stretch(far, last);
            s.keep[far] = KeepZoom::ANCHOR;
        } else {
            stretch(0, last);
        }
        for (&i, &k) in s.seq[1..last].iter().zip(&s.keep[1..last]) {
            keep[i as usize] = k.max(KeepZoom::ANCHOR);
        }
    }
}

// The vertex of `range` farthest from `from`, ties to the smaller coordinate, then the first.
fn farthest(xy: &[Pos], from: Pos, range: std::ops::Range<usize>) -> usize {
    range
        .max_by(|&i, &j| {
            dist2(from, xy[i])
                .cmp(&dist2(from, xy[j]))
                .then(xy[j].cmp(&xy[i]))
                .then(j.cmp(&i))
        })
        .unwrap_or(0)
}

#[inline]
fn dist2(a: Pos, b: Pos) -> u64 {
    let dx = u64::from(a[0].abs_diff(b[0]));
    let dy = u64::from(a[1].abs_diff(b[1]));
    dx * dx + dy * dy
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
        let mut s = KeepScratch::default();
        for simplify in [Simplify::Dp, Simplify::Vw] {
            for anchors in [&[][..], &[3][..], &[2, 4][..]] {
                let back: Vec<u32> = anchors.iter().rev().map(|&a| (n - 1) as u32 - a).collect();
                let (mut a, mut b) = (Vec::new(), Vec::new());
                let rule = KeepRule {
                    simplify,
                    finest_tol_px: 0.1,
                    store: KeepZoom::MAX,
                };
                let mut run = |xy: &[Pos], anchors: &[u32], out: &mut Vec<KeepZoom>| {
                    keep_zooms(rule, xy, false, anchors, &mut s, out);
                };
                run(&forward, anchors, &mut a);
                run(&reverse, &back, &mut b);
                b.reverse();
                assert_eq!(a, b, "{simplify:?}, anchors {anchors:?}");
                assert!(a.iter().any(|&k| k != a[1]), "keep zooms are not all equal");
            }
        }
    }
}
