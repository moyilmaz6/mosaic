use std::ops::Mul;

use kiln_core::{KeepZoom, Pos};
use kiln_math as math;

#[derive(Clone, Debug, Default)]
pub(crate) struct Scratch {
    stack: Vec<(u32, u32, f64)>,
}

// Douglas-Peucker over one stretch: each interior vertex's keep-zoom, descending only while present at `store`.
pub(crate) fn stretch(
    pts: &[Pos],
    tol0: f64,
    store: KeepZoom,
    s: &mut Scratch,
    keep: &mut [KeepZoom],
) {
    let wide = {
        let (lo, hi) = pts.iter().fold(([u32::MAX; 2], [0; 2]), |(lo, hi), p| {
            (
                [lo[0].min(p[0]), lo[1].min(p[1])],
                [hi[0].max(p[0]), hi[1].max(p[1])],
            )
        });
        hi[0] - lo[0] >= 1 << 15 || hi[1] - lo[1] >= 1 << 15
    };
    s.stack.push((0, pts.len() as u32 - 1, f64::INFINITY));
    while let Some((lo, hi, parent)) = s.stack.pop() {
        let span = &pts[lo as usize..=hi as usize];
        let found = if wide {
            farthest::<u128>(span)
        } else {
            farthest::<u64>(span)
        };
        let Some((best, d)) = found else {
            continue;
        };
        let best = lo + best as u32;
        let importance = d.min(parent);
        let k = KeepZoom::from_zoom(math::log2(tol0 / importance));
        keep[best as usize] = k;
        if k.present(store) {
            s.stack
                .extend([(lo, best, importance), (best, hi, importance)]);
        }
    }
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
