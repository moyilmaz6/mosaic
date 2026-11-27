use std::cmp::Ordering;
use std::ops::{Add, Mul, Sub};

use kiln_core::GridXY;

use crate::Rings;

// No crossings, no self-touch, no spikes, correct winding, in every feature.
pub fn is_valid(rings: &Rings) -> bool {
    let mut s = ValidScratch::default();
    (0..rings.features.len()).all(|f| feature_valid(rings, f, &mut s))
}

// One thread's buffers for `feature_valid`.
#[derive(Default)]
pub struct ValidScratch {
    segs: Vec<Seg>,
    active: Vec<u32>,
    // Grid: per cell the start of its segments in `ids` (cells + 1 entries).
    starts: Vec<u32>,
    ids: Vec<u32>,
}

#[derive(Clone, Copy)]
pub(crate) struct Seg {
    pub prev: GridXY,
    pub a: GridXY,
    pub b: GridXY,
    pub next: GridXY,
    pub ring: u32,
    pub at: u32,
    pub len: u32,
    pub min_x: i32,
    pub max_x: i32,
    pub min_y: i32,
    pub max_y: i32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Meet {
    None,
    Touch(GridXY),
    Cross,
    Overlap,
}

// Up to this many segments every pair is tested in place: n^2 / 2 box tests on ring points stay below
// building n segment records, sorting them and sweeping.
const PAIRS: usize = 48;
// Above this many segments candidate pairs come from a uniform grid instead of the x-sweep, whose
// active list grows with every segment overlapping the sweep line.
const GRID: usize = 256;
// Grid cells per segment, and the most cell entries per segment before the sweep is cheaper.
const CELLS_PER_SEG: u64 = 2;
const ENTRIES_PER_SEG: usize = 8;
// Coordinates below this magnitude keep every product of the predicate in i64.
pub(crate) const SMALL: u32 = 1 << 29;

pub(crate) fn ring_xy(rings: &Rings, r: u32) -> &[GridXY] {
    let range = rings.rings[r as usize].clone();
    &rings.xy[range.start as usize..range.end as usize]
}

fn ring_ids(rings: &Rings, f: usize) -> impl Iterator<Item = u32> + '_ {
    rings.features[f]
        .clone()
        .flat_map(|p| rings.polygons[p as usize].clone())
}

// `is_valid` for feature `f`.
pub fn feature_valid(rings: &Rings, f: usize, s: &mut ValidScratch) -> bool {
    let Some(small) = ring_checks(rings, f) else {
        return false;
    };
    let count: usize = ring_ids(rings, f).map(|r| ring_xy(rings, r).len()).sum();
    if count <= PAIRS {
        return if small {
            pairs_free::<i64>(rings, f)
        } else {
            pairs_free::<i128>(rings, f)
        };
    }
    let segs = &mut s.segs;
    segs.clear();
    for r in ring_ids(rings, f) {
        let ring = ring_xy(rings, r);
        segs.extend((0..ring.len()).map(|i| seg(ring, r, i)));
    }
    if count > GRID {
        let grid = Grid::new(segs);
        if grid.fill(segs, &mut s.starts, &mut s.ids) {
            return if small {
                grid.free::<i64>(segs, &s.starts, &s.ids)
            } else {
                grid.free::<i128>(segs, &s.starts, &s.ids)
            };
        }
    }
    if small {
        crossing_free::<i64>(segs, &mut s.active)
    } else {
        crossing_free::<i128>(segs, &mut s.active)
    }
}

pub(crate) fn ring_checks(rings: &Rings, f: usize) -> Option<bool> {
    let mut small = true;
    for p in rings.features[f].clone() {
        for (k, r) in rings.polygons[p as usize].clone().enumerate() {
            let ring = ring_xy(rings, r);
            let n = ring.len();
            if n < 3 {
                return None;
            }
            let area = area2(ring);
            if area == 0 || (k == 0) != (area > 0) {
                return None;
            }
            for i in 0..n {
                let (a, b) = (ring[i], ring[(i + 1) % n]);
                if a == b {
                    return None;
                }
                small &= a.x.unsigned_abs() < SMALL && a.y.unsigned_abs() < SMALL;
            }
        }
    }
    Some(small)
}

// A uniform grid over the segments' extent, about CELLS_PER_SEG cells per segment, each cell
// listing the segments whose closed box covers it.
struct Grid {
    x0: i64,
    y0: i64,
    w: i64,
    h: i64,
    nx: i64,
    cells: usize,
}

impl Grid {
    fn new(segs: &[Seg]) -> Grid {
        let (x0, y0, x1, y1) = segs.iter().fold(
            (i64::MAX, i64::MAX, i64::MIN, i64::MIN),
            |(a, b, c, d), s| {
                (
                    a.min(s.min_x.into()),
                    b.min(s.min_y.into()),
                    c.max(s.max_x.into()),
                    d.max(s.max_y.into()),
                )
            },
        );
        let (dx, dy) = ((x1 - x0 + 1) as u64, (y1 - y0 + 1) as u64);
        let target = CELLS_PER_SEG * segs.len() as u64;
        let gx = ((target as f64 * dx as f64 / dy as f64).sqrt() as u64).clamp(1, target);
        let gy = (target / gx).max(1);
        let (w, h) = (dx.div_ceil(gx), dy.div_ceil(gy));
        let nx = dx.div_ceil(w);
        Grid {
            x0,
            y0,
            w: w as i64,
            h: h as i64,
            nx: nx as i64,
            cells: (nx * dy.div_ceil(h)) as usize,
        }
    }

    // The cell column and row holding (x, y).
    #[inline]
    fn at(&self, x: i32, y: i32) -> (i64, i64) {
        (
            (i64::from(x) - self.x0) / self.w,
            (i64::from(y) - self.y0) / self.h,
        )
    }

    // The cells a segment's closed box covers: columns and rows, inclusive.
    #[inline]
    fn span(&self, s: &Seg) -> ([i64; 2], [i64; 2]) {
        let (cx0, cy0) = self.at(s.min_x, s.min_y);
        let (cx1, cy1) = self.at(s.max_x, s.max_y);
        ([cx0, cx1], [cy0, cy1])
    }

    #[inline]
    fn each(&self, s: &Seg, mut f: impl FnMut(usize)) {
        let ([cx0, cx1], [cy0, cy1]) = self.span(s);
        for cy in cy0..=cy1 {
            for cx in cx0..=cx1 {
                f((cy * self.nx + cx) as usize);
            }
        }
    }

    // Lists each segment in its cells; false, filling nothing, when that takes more than
    // ENTRIES_PER_SEG entries per segment.
    fn fill(&self, segs: &[Seg], starts: &mut Vec<u32>, ids: &mut Vec<u32>) -> bool {
        let mut total = 0usize;
        for s in segs {
            let ([cx0, cx1], [cy0, cy1]) = self.span(s);
            total += ((cx1 - cx0 + 1) * (cy1 - cy0 + 1)) as usize;
            if total > ENTRIES_PER_SEG * segs.len() {
                return false;
            }
        }
        starts.clear();
        starts.resize(self.cells + 1, 0);
        for s in segs {
            self.each(s, |c| starts[c] += 1);
        }
        let mut at = 0;
        for n in starts.iter_mut() {
            at += *n;
            *n = at;
        }
        ids.clear();
        ids.resize(total, 0);
        for (i, s) in (0u32..).zip(segs) {
            self.each(s, |c| {
                starts[c] -= 1;
                ids[starts[c] as usize] = i;
            });
        }
        true
    }

    // `crossing_free` over the pairs of each cell; a pair whose closed boxes meet is tested only in
    // the cell holding the low corner of their meet, which both cover.
    fn free<T: Wide>(&self, segs: &[Seg], starts: &[u32], ids: &[u32]) -> bool {
        for (c, w) in starts.windows(2).enumerate() {
            let list = &ids[w[0] as usize..w[1] as usize];
            if list.len() < 2 {
                continue;
            }
            let here = ((c as i64) % self.nx, (c as i64) / self.nx);
            for (k, &i) in list.iter().enumerate() {
                let s = &segs[i as usize];
                for &j in &list[k + 1..] {
                    let t = &segs[j as usize];
                    let meet = t.min_x <= s.max_x
                        && s.min_x <= t.max_x
                        && t.min_y <= s.max_y
                        && s.min_y <= t.max_y;
                    if meet
                        && self.at(s.min_x.max(t.min_x), s.min_y.max(t.min_y)) == here
                        && conflict::<T>(s, t)
                    {
                        return false;
                    }
                }
            }
        }
        true
    }
}

// Segment i of ring r.
#[inline]
pub(crate) fn seg(ring: &[GridXY], r: u32, i: usize) -> Seg {
    let n = ring.len();
    let (a, b) = (ring[i], ring[(i + 1) % n]);
    Seg {
        prev: ring[(i + n - 1) % n],
        a,
        b,
        next: ring[(i + 2) % n],
        ring: r,
        at: i as u32,
        len: n as u32,
        min_x: a.x.min(b.x),
        max_x: a.x.max(b.x),
        min_y: a.y.min(b.y),
        max_y: a.y.max(b.y),
    }
}

// `crossing_free` straight from the rings: each segment against every earlier one, a record made
// only for a pair whose closed boxes meet.
fn pairs_free<T: Wide>(rings: &Rings, f: usize) -> bool {
    for (u, r) in ring_ids(rings, f).enumerate() {
        let ring = ring_xy(rings, r);
        for i in 0..ring.len() {
            let s = seg(ring, r, i);
            for q in ring_ids(rings, f).take(u + 1) {
                let other = ring_xy(rings, q);
                let m = if q == r { i } else { other.len() };
                for j in 0..m {
                    let (a, b) = (other[j], other[if j + 1 < other.len() { j + 1 } else { 0 }]);
                    let near = a.x.min(b.x) <= s.max_x
                        && s.min_x <= a.x.max(b.x)
                        && a.y.min(b.y) <= s.max_y
                        && s.min_y <= a.y.max(b.y);
                    if near && conflict::<T>(&s, &seg(other, q, j)) {
                        return false;
                    }
                }
            }
        }
    }
    true
}

// Every pair of segments whose closed boxes meet is tested; the result does not depend on the order.
fn crossing_free<T: Wide>(segs: &mut [Seg], active: &mut Vec<u32>) -> bool {
    segs.sort_unstable_by_key(|s| s.min_x);
    active.clear();
    for (i, s) in segs.iter().enumerate() {
        let mut k = 0;
        while k < active.len() {
            let t = &segs[active[k] as usize];
            if t.max_x < s.min_x {
                active.swap_remove(k);
                continue;
            }
            if t.min_y <= s.max_y && s.min_y <= t.max_y && conflict::<T>(s, t) {
                return false;
            }
            k += 1;
        }
        active.push(i as u32);
    }
    true
}

// The integer the predicate computes in: i64 for small coordinates, i128 otherwise.
pub(crate) trait Wide:
    Copy + Ord + Default + From<i32> + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self>
{
}

impl Wide for i64 {}
impl Wide for i128 {}

pub(crate) fn conflict<T: Wide>(s: &Seg, t: &Seg) -> bool {
    let meet = meet::<T>(s, t);
    if s.ring != t.ring {
        return match meet {
            Meet::Touch(p) => crosses_at::<T>(s, t, p),
            m => m != Meet::None,
        };
    }
    let adjacent = (s.at + 1) % s.len == t.at || (t.at + 1) % t.len == s.at;
    if adjacent {
        meet == Meet::Overlap
    } else {
        meet != Meet::None
    }
}

pub(crate) fn meet<T: Wide>(s: &Seg, t: &Seg) -> Meet {
    let zero = T::default();
    let o1 = orient::<T>(s.a, s.b, t.a);
    let o2 = orient::<T>(s.a, s.b, t.b);
    let o3 = orient::<T>(t.a, t.b, s.a);
    let o4 = orient::<T>(t.a, t.b, s.b);
    let sign = |o: T| o.cmp(&zero) as i8;
    if o1 == zero && o2 == zero {
        let key = |p: GridXY| if s.a.x != s.b.x { p.x } else { p.y };
        let lo = key(s.a).min(key(s.b)).max(key(t.a).min(key(t.b)));
        let hi = key(s.a).max(key(s.b)).min(key(t.a).max(key(t.b)));
        return match lo.cmp(&hi) {
            Ordering::Less => Meet::Overlap,
            Ordering::Greater => Meet::None,
            Ordering::Equal => [s.a, s.b, t.a, t.b]
                .into_iter()
                .find(|&p| key(p) == lo)
                .map_or(Meet::None, Meet::Touch),
        };
    }
    if sign(o1) * sign(o2) < 0 && sign(o3) * sign(o4) < 0 {
        return Meet::Cross;
    }
    [
        (o1, t.a, s.a, s.b),
        (o2, t.b, s.a, s.b),
        (o3, s.a, t.a, t.b),
        (o4, s.b, t.a, t.b),
    ]
    .into_iter()
    .find(|&(o, p, a, b)| o == zero && within(a, b, p))
    .map_or(Meet::None, |(_, p, _, _)| Meet::Touch(p))
}

// Two rings that touch at `p` cross there when the second ring's rays lie on both sides of the first's.
fn crosses_at<T: Wide>(s: &Seg, t: &Seg, p: GridXY) -> bool {
    let (u, v) = rays::<T>(s, p);
    let (q1, q2) = rays::<T>(t, p);
    let along = |q| same_dir(q, u) || same_dir(q, v);
    if along(q1) || along(q2) {
        return false;
    }
    let inside = |q| turn::<T>(u, q, v) == Ordering::Less;
    inside(q1) != inside(q2)
}

fn rays<T: Wide>(s: &Seg, p: GridXY) -> ([T; 2], [T; 2]) {
    let (u, v) = if p == s.a {
        (s.prev, s.b)
    } else if p == s.b {
        (s.a, s.next)
    } else {
        (s.a, s.b)
    };
    (vec2(p, u), vec2(p, v))
}

fn vec2<T: Wide>(a: GridXY, b: GridXY) -> [T; 2] {
    let d = |a: i32, b: i32| T::from(b) - T::from(a);
    [d(a.x, b.x), d(a.y, b.y)]
}

fn cross2<T: Wide>(a: [T; 2], b: [T; 2]) -> T {
    a[0] * b[1] - a[1] * b[0]
}

fn dot2<T: Wide>(a: [T; 2], b: [T; 2]) -> T {
    a[0] * b[0] + a[1] * b[1]
}

fn turn<T: Wide>(r: [T; 2], a: [T; 2], b: [T; 2]) -> Ordering {
    let zero = T::default();
    let half = |d| {
        let c = cross2(r, d);
        c < zero || (c == zero && dot2(r, d) < zero)
    };
    half(a).cmp(&half(b)).then_with(|| zero.cmp(&cross2(a, b)))
}

fn within(a: GridXY, b: GridXY, p: GridXY) -> bool {
    a.x.min(b.x) <= p.x && p.x <= a.x.max(b.x) && a.y.min(b.y) <= p.y && p.y <= a.y.max(b.y)
}

fn same_dir<T: Wide>(a: [T; 2], b: [T; 2]) -> bool {
    let zero = T::default();
    cross2(a, b) == zero && dot2(a, b) > zero
}

pub(crate) fn vector(a: GridXY, b: GridXY) -> [i64; 2] {
    [b.x as i64 - a.x as i64, b.y as i64 - a.y as i64]
}

pub(crate) fn cross(a: [i64; 2], b: [i64; 2]) -> i128 {
    a[0] as i128 * b[1] as i128 - a[1] as i128 * b[0] as i128
}

fn dot(a: [i64; 2], b: [i64; 2]) -> i128 {
    a[0] as i128 * b[0] as i128 + a[1] as i128 * b[1] as i128
}

pub(crate) fn orient<T: Wide>(a: GridXY, b: GridXY, c: GridXY) -> T {
    cross2(vec2(a, b), vec2(a, c))
}

// Orders directions by their angle from `r`, turning from +x towards +y, in [0, 360).
pub(crate) fn turn_order(r: [i64; 2], a: [i64; 2], b: [i64; 2]) -> Ordering {
    let half = |d| {
        let c = cross(r, d);
        c < 0 || (c == 0 && dot(r, d) < 0)
    };
    half(a).cmp(&half(b)).then_with(|| 0.cmp(&cross(a, b)))
}

pub(crate) fn flat(ring: &[GridXY]) -> bool {
    let Some(&a) = ring.first() else {
        return true;
    };
    let Some(&b) = ring.iter().find(|&&p| p != a) else {
        return true;
    };
    let d = |p: GridXY| {
        (
            i128::from(p.x) - i128::from(a.x),
            i128::from(p.y) - i128::from(a.y),
        )
    };
    let u = d(b);
    ring.iter().all(|&p| {
        let v = d(p);
        u.0 * v.1 == u.1 * v.0
    })
}

// Twice the signed area; positive for an outer ring (clockwise with y down).
pub(crate) fn area2(ring: &[GridXY]) -> i128 {
    let n = ring.len();
    if ring
        .iter()
        .all(|p| p.x.unsigned_abs() < SMALL && p.y.unsigned_abs() < SMALL)
    {
        // Exact: the true sum fits i64, so wrapping partial sums do not matter.
        let sum = (0..n).fold(0i64, |acc, i| {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            let t = i64::from(a.x) * i64::from(b.y) - i64::from(b.x) * i64::from(a.y);
            acc.wrapping_add(t)
        });
        return i128::from(sum);
    }
    (0..n)
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            a.x as i128 * b.y as i128 - b.x as i128 * a.y as i128
        })
        .sum()
}
