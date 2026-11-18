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
}

#[derive(Clone, Copy)]
struct Seg {
    prev: GridXY,
    a: GridXY,
    b: GridXY,
    next: GridXY,
    ring: u32,
    at: u32,
    len: u32,
    min_x: i32,
    max_x: i32,
    min_y: i32,
    max_y: i32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Meet {
    None,
    Touch(GridXY),
    Cross,
    Overlap,
}

// Below this many segments every pair is tested without a sort.
const PAIRS: usize = 48;
// Coordinates below this magnitude keep every product of the predicate in i64.
const SMALL: u32 = 1 << 29;

// `is_valid` for feature `f`.
pub fn feature_valid(rings: &Rings, f: usize, s: &mut ValidScratch) -> bool {
    let segs = &mut s.segs;
    segs.clear();
    let mut small = true;
    for p in rings.features[f].clone() {
        for (k, r) in rings.polygons[p as usize].clone().enumerate() {
            let range = rings.rings[r as usize].clone();
            let ring = &rings.xy[range.start as usize..range.end as usize];
            let n = ring.len();
            if n < 3 {
                return false;
            }
            let area = area2(ring);
            if area == 0 || (k == 0) != (area > 0) {
                return false;
            }
            for i in 0..n {
                let (a, b) = (ring[i], ring[(i + 1) % n]);
                if a == b {
                    return false;
                }
                small &= a.x.unsigned_abs() < SMALL && a.y.unsigned_abs() < SMALL;
                segs.push(Seg {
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
                });
            }
        }
    }
    if small {
        crossing_free::<i64>(segs, &mut s.active)
    } else {
        crossing_free::<i128>(segs, &mut s.active)
    }
}

// Every pair of segments whose closed boxes meet is tested; the result does not depend on the order.
fn crossing_free<T: Wide>(segs: &mut [Seg], active: &mut Vec<u32>) -> bool {
    let near = |s: &Seg, t: &Seg| {
        t.min_x <= s.max_x && s.min_x <= t.max_x && t.min_y <= s.max_y && s.min_y <= t.max_y
    };
    if segs.len() <= PAIRS {
        return (0..segs.len()).all(|i| {
            let s = &segs[i];
            segs[..i]
                .iter()
                .all(|t| !(near(s, t) && conflict::<T>(s, t)))
        });
    }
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
trait Wide:
    Copy + Ord + Default + From<i32> + Add<Output = Self> + Sub<Output = Self> + Mul<Output = Self>
{
}

impl Wide for i64 {}
impl Wide for i128 {}

fn conflict<T: Wide>(s: &Seg, t: &Seg) -> bool {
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

fn meet<T: Wide>(s: &Seg, t: &Seg) -> Meet {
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

fn orient<T: Wide>(a: GridXY, b: GridXY, c: GridXY) -> T {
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
