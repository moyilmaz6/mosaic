use std::cmp::Ordering;
use std::collections::BinaryHeap;

use kiln_core::{GRID_SHIFT, Node, Pos};

use crate::interior::{InteriorScratch, holds_cell, interior_nodes};

const WORLD_BITS: u32 = 32 - GRID_SHIFT;
// Interior cells are at most 1/16 of the polygon's extent, and at least 2 grid steps so a centre is a grid point.
const CELLS_ACROSS: u32 = 16;
const MAX_LEVEL: u8 = WORLD_BITS as u8 - 1;
// The polylabel fallback evaluates at most this many cells.
const MAX_PROBES: usize = 1024;
// Above this many vertices, polylabel searches a simplified copy, its tolerance this fraction of the extent.
const SIMPLIFY_ABOVE: usize = 1024;
const SIMPLIFY_SHARE: f64 = 1.0 / 2048.0;

#[derive(Clone, Debug, Default)]
pub struct LabelScratch {
    interior: InteriorScratch,
    nodes: Vec<(Node, i8)>,
    probes: BinaryHeap<Probe>,
    xs: Vec<f64>,
    simple: Simplified,
}

// A label point of one polygon whose unclosed rings end at `ends` (outer first), inside it and off its holes: the
// centre of its largest interior cell (ties by Hilbert index) at the extent's level, else the deepest
// point of a bounded polylabel search (over a simplified copy of a large polygon, checked against the polygon).
pub fn label_anchor(xy: &[Pos], ends: &[u32], s: &mut LabelScratch) -> Pos {
    let outer = &xy[..ends[0] as usize];
    let (lo, hi) = outer.iter().fold(([u32::MAX; 2], [0; 2]), |(lo, hi), p| {
        (
            [lo[0].min(p[0]), lo[1].min(p[1])],
            [hi[0].max(p[0]), hi[1].max(p[1])],
        )
    });
    let extent = (hi[0] - lo[0]).max(hi[1] - lo[1]);
    let size_bits = (extent / CELLS_ACROSS).max(2).ilog2();
    let level = (WORLD_BITS - size_bits).min(u32::from(MAX_LEVEL)) as u8;
    if holds_cell(lo, hi, level) {
        s.nodes.clear();
        interior_nodes(xy, ends, level, &mut s.interior, &mut s.nodes);
        if let Some((n, _)) = s.nodes.iter().min_by_key(|(n, _)| (n.z, n.hilbert())) {
            let shift = WORLD_BITS - u32::from(n.z);
            let centre = |c: u32| (c << shift) + (1 << (shift - 1));
            return [centre(n.x), centre(n.y)];
        }
    }
    let found = if xy.len() <= SIMPLIFY_ABOVE {
        polylabel(xy, ends, lo, hi, &mut s.probes)
    } else {
        let tol = f64::from(extent) * SIMPLIFY_SHARE;
        s.simple.of(xy, ends, tol);
        let Simplified {
            xy: sxy,
            ends: sends,
            ..
        } = &s.simple;
        (!sends.is_empty())
            .then(|| polylabel(sxy, sends, lo, hi, &mut s.probes))
            .flatten()
            .filter(|p| signed_distance(f64::from(p[0]), f64::from(p[1]), xy, ends) >= 1.0)
    };
    found.unwrap_or_else(|| widest_span(xy, ends, lo, hi, &mut s.xs))
}

// Even-odd over every unclosed ring; p reads as nudged right, then far less down, so an edge point has one answer.
pub fn holds_point(xy: &[Pos], ends: &[u32], p: Pos) -> bool {
    let (px, py) = (i64::from(p[0]), i64::from(p[1]));
    let mut inside = false;
    for (a, b) in segments(xy, ends) {
        let (a, b) = if a[1] <= b[1] { (a, b) } else { (b, a) };
        let (ax, ay, bx, by) = (
            i64::from(a[0]),
            i64::from(a[1]),
            i64::from(b[0]),
            i64::from(b[1]),
        );
        if ay <= py && py < by && (ax - px) * (by - ay) + (py - ay) * (bx - ax) > 0 {
            inside = !inside;
        }
    }
    inside
}

// A copy of a polygon's rings simplified by Douglas-Peucker, each from its first vertex and the vertex
// farthest from it; a hole left with under 3 vertices is dropped, and an outer one empties the copy.
#[derive(Clone, Debug, Default)]
struct Simplified {
    xy: Vec<Pos>,
    ends: Vec<u32>,
    keep: Vec<bool>,
    stack: Vec<(usize, usize)>,
}

impl Simplified {
    fn of(&mut self, xy: &[Pos], ends: &[u32], tol: f64) {
        self.xy.clear();
        self.ends.clear();
        let mut start = 0;
        for (r, &end) in ends.iter().enumerate() {
            let ring = &xy[start..end as usize];
            start = end as usize;
            let before = self.xy.len();
            self.ring(ring, tol);
            if self.xy.len() - before >= 3 {
                self.ends.push(self.xy.len() as u32);
            } else if r == 0 {
                self.xy.clear();
                return;
            } else {
                self.xy.truncate(before);
            }
        }
    }

    fn ring(&mut self, ring: &[Pos], tol: f64) {
        let n = ring.len();
        if n <= 3 {
            self.xy.extend_from_slice(ring);
            return;
        }
        let at = |i: usize| {
            let p = ring[i % n];
            (f64::from(p[0]), f64::from(p[1]))
        };
        let (x0, y0) = at(0);
        let far = (1..n)
            .max_by(|&i, &j| {
                let d = |k| {
                    let (x, y) = at(k);
                    (x - x0).powi(2) + (y - y0).powi(2)
                };
                d(i).total_cmp(&d(j)).then(j.cmp(&i))
            })
            .unwrap_or(1);
        self.keep.clear();
        self.keep.resize(n, false);
        self.keep[0] = true;
        self.keep[far] = true;
        self.stack.clear();
        self.stack.extend([(0, far), (far, n)]);
        while let Some((a, b)) = self.stack.pop() {
            let ((ax, ay), (bx, by)) = (at(a), at(b));
            let (dx, dy) = (bx - ax, by - ay);
            let len = dx.hypot(dy);
            let best = (a + 1..b)
                .map(|k| {
                    let (x, y) = at(k);
                    let d = if len > 0.0 {
                        ((x - ax) * dy - (y - ay) * dx).abs() / len
                    } else {
                        (x - ax).hypot(y - ay)
                    };
                    (k, d)
                })
                .max_by(|p, q| p.1.total_cmp(&q.1).then(q.0.cmp(&p.0)));
            if let Some((k, d)) = best
                && d > tol
            {
                self.keep[k] = true;
                self.stack.extend([(a, k), (k, b)]);
            }
        }
        self.xy.extend(
            ring.iter()
                .zip(&self.keep)
                .filter(|(_, k)| **k)
                .map(|(p, _)| *p),
        );
    }
}

// A cell of the search: its centre, half its side, the signed distance of the centre to the boundary
// (positive inside) and the most any point of the cell can have.
#[derive(Clone, Copy, Debug)]
struct Probe {
    x: f64,
    y: f64,
    h: f64,
    d: f64,
    max: f64,
}

impl Probe {
    fn new(x: f64, y: f64, h: f64, xy: &[Pos], ends: &[u32]) -> Probe {
        let d = signed_distance(x, y, xy, ends);
        Probe {
            x,
            y,
            h,
            d,
            max: d + h * std::f64::consts::SQRT_2,
        }
    }
}

impl PartialEq for Probe {
    fn eq(&self, other: &Probe) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Probe {}

impl PartialOrd for Probe {
    fn partial_cmp(&self, other: &Probe) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Probe {
    fn cmp(&self, other: &Probe) -> Ordering {
        self.max
            .total_cmp(&other.max)
            .then(other.y.total_cmp(&self.y))
            .then(other.x.total_cmp(&self.x))
    }
}

// The pole of inaccessibility to within a grid step or MAX_PROBES cells; None unless it is a step inside.
fn polylabel(
    xy: &[Pos],
    ends: &[u32],
    lo: Pos,
    hi: Pos,
    probes: &mut BinaryHeap<Probe>,
) -> Option<Pos> {
    let (w, h) = (f64::from(hi[0] - lo[0]), f64::from(hi[1] - lo[1]));
    let n = MAX_PROBES as f64;
    let cell = w.min(h).max((w * h / n).sqrt()).max(w.max(h) / n);
    if cell <= 0.0 {
        return None;
    }
    probes.clear();
    let (x0, y0) = (f64::from(lo[0]), f64::from(lo[1]));
    let mut y = y0;
    while y < y0 + h {
        let mut x = x0;
        while x < x0 + w {
            probes.push(Probe::new(
                x + cell / 2.0,
                y + cell / 2.0,
                cell / 2.0,
                xy,
                ends,
            ));
            x += cell;
        }
        y += cell;
    }
    let (cx, cy) = centroid(&xy[..ends[0] as usize]);
    let mut best = Probe::new(cx, cy, 0.0, xy, ends);
    let mut count = probes.len();
    while let Some(p) = probes.pop() {
        if p.d > best.d {
            best = p;
        }
        if p.max - best.d <= 1.0 || count >= MAX_PROBES {
            continue;
        }
        let h = p.h / 2.0;
        for (dx, dy) in [(-h, -h), (h, -h), (-h, h), (h, h)] {
            probes.push(Probe::new(p.x + dx, p.y + dy, h, xy, ends));
        }
        count += 4;
    }
    (best.d >= 1.0).then(|| [best.x.round() as u32, best.y.round() as u32])
}

// The middle of the widest inside span of the row halfway down the polygon: inside whenever the polygon is.
fn widest_span(xy: &[Pos], ends: &[u32], lo: Pos, hi: Pos, xs: &mut Vec<f64>) -> Pos {
    let row = f64::from(lo[1]) + f64::from(hi[1] - lo[1]) / 2.0 + 0.25;
    xs.clear();
    for (a, b) in segments(xy, ends) {
        let (ay, by) = (f64::from(a[1]), f64::from(b[1]));
        if (ay < row) != (by < row) {
            let (ax, bx) = (f64::from(a[0]), f64::from(b[0]));
            xs.push(ax + (row - ay) * (bx - ax) / (by - ay));
        }
    }
    xs.sort_unstable_by(f64::total_cmp);
    let (spans, _) = xs.as_chunks::<2>();
    let mid = spans
        .iter()
        .max_by(|[a0, a1], [b0, b1]| (a1 - a0).total_cmp(&(b1 - b0)))
        .map_or(f64::from(lo[0]), |[x0, x1]| (x0 + x1) / 2.0);
    [mid.round() as u32, row.round() as u32]
}

fn segments<'a>(xy: &'a [Pos], ends: &'a [u32]) -> impl Iterator<Item = (Pos, Pos)> + 'a {
    ends.iter()
        .scan(0, |start, &end| {
            let ring = &xy[*start as usize..end as usize];
            *start = end;
            Some(ring)
        })
        .flat_map(|ring| {
            ring.iter()
                .zip(ring.iter().cycle().skip(1))
                .map(|(&a, &b)| (a, b))
        })
}

// Distance to the nearest edge of any ring, negative outside by the even-odd rule.
fn signed_distance(x: f64, y: f64, xy: &[Pos], ends: &[u32]) -> f64 {
    let mut inside = false;
    let mut nearest = f64::INFINITY;
    for (a, b) in segments(xy, ends) {
        let (ax, ay, bx, by) = (
            f64::from(a[0]),
            f64::from(a[1]),
            f64::from(b[0]),
            f64::from(b[1]),
        );
        if (ay > y) != (by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax {
            inside = !inside;
        }
        let (dx, dy) = (bx - ax, by - ay);
        let len2 = dx * dx + dy * dy;
        let t = if len2 > 0.0 {
            (((x - ax) * dx + (y - ay) * dy) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let (px, py) = (ax + t * dx - x, ay + t * dy - y);
        nearest = nearest.min(px * px + py * py);
    }
    let d = nearest.sqrt();
    if inside { d } else { -d }
}

// The area centroid of a ring, relative to its first vertex for precision; its first vertex when it has no area.
fn centroid(ring: &[Pos]) -> (f64, f64) {
    let o = (f64::from(ring[0][0]), f64::from(ring[0][1]));
    let (mut a2, mut cx, mut cy) = (0.0, 0.0, 0.0);
    for (a, b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
        let (x0, y0) = (f64::from(a[0]) - o.0, f64::from(a[1]) - o.1);
        let (x1, y1) = (f64::from(b[0]) - o.0, f64::from(b[1]) - o.1);
        let cross = x0 * y1 - x1 * y0;
        a2 += cross;
        cx += (x0 + x1) * cross;
        cy += (y0 + y1) * cross;
    }
    if a2 == 0.0 {
        return o;
    }
    (o.0 + cx / (3.0 * a2), o.1 + cy / (3.0 * a2))
}
