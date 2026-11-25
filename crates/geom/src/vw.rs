use std::cmp::Reverse;
use std::collections::BinaryHeap;

use kiln_core::{KeepZoom, Pos};
use kiln_math as math;

#[derive(Clone, Debug, Default)]
pub(crate) struct Scratch {
    prev: Vec<u32>,
    next: Vec<u32>,
    // Per vertex: a bound in world units on how far the original vertices under the chord starting there lie from it.
    dev: Vec<f64>,
    generation: Vec<u32>,
    heap: BinaryHeap<Reverse<(u64, u32, u32)>>,
}

// Hierarchical Visvalingam-Whyatt over one stretch, floored at DP's displacement bound; each interior vertex's keep-zoom.
pub(crate) fn stretch(pts: &[Pos], tol0: f64, s: &mut Scratch, keep: &mut [KeepZoom]) {
    let n = pts.len();
    if n < 3 {
        return;
    }
    s.prev.clear();
    s.prev.extend((0..n as u32).map(|i| i.wrapping_sub(1)));
    s.next.clear();
    s.next.extend(1..=n as u32);
    s.dev.clear();
    s.dev.resize(n, 0.0);
    s.generation.clear();
    s.generation.resize(n, 0);
    s.heap.clear();
    for v in 1..n - 1 {
        let (key, _) = cost(pts, s, v);
        s.heap.push(Reverse((key.to_bits(), v as u32, 0)));
    }
    let mut last = 0.0f64;
    while let Some(Reverse((_, v, generation))) = s.heap.pop() {
        let v = v as usize;
        if generation != s.generation[v] {
            continue;
        }
        let (key, span) = cost(pts, s, v);
        let eff = key.max(last);
        last = eff;
        keep[v] = if eff == 0.0 {
            KeepZoom::MAX
        } else {
            KeepZoom::from_zoom(math::log2(tol0 / eff))
        };
        let (p, q) = (s.prev[v] as usize, s.next[v] as usize);
        s.dev[p] = span;
        s.next[p] = q as u32;
        s.prev[q] = p as u32;
        s.generation[v] = u32::MAX;
        for u in [p, q] {
            if u != 0 && u != n - 1 {
                s.generation[u] += 1;
                let (key, _) = cost(pts, s, u);
                s.heap
                    .push(Reverse((key.to_bits(), u as u32, s.generation[u])));
            }
        }
    }
}

// Vertex v's removal key and the deviation bound of the chord its removal leaves, in world units.
fn cost(pts: &[Pos], s: &Scratch, v: usize) -> (f64, f64) {
    let g = |i: u32| {
        let p = pts[i as usize];
        [i64::from(p[0]), i64::from(p[1])]
    };
    let (p, q) = (s.prev[v], s.next[v]);
    let (a, b, c) = (g(p), g(v as u32), g(q));
    let (dx, dy) = (c[0] - a[0], c[1] - a[1]);
    let (px, py) = (b[0] - a[0], b[1] - a[1]);
    let cross = (px * dy - py * dx).unsigned_abs() as f64;
    let d_area = 16.0 * (cross / 2.0).sqrt();
    let len2 = dx * dx + dy * dy;
    let dot = px * dx + py * dy;
    let norm = |x: i64, y: i64| ((x * x + y * y) as f64).sqrt();
    let h = 16.0
        * if dot <= 0 || len2 == 0 {
            norm(px, py)
        } else if dot >= len2 {
            norm(b[0] - c[0], b[1] - c[1])
        } else {
            cross / (len2 as f64).sqrt()
        };
    let span = s.dev[p as usize].max(s.dev[v]) + h;
    (d_area.max(span), span)
}
