use std::cmp::Ordering;
use std::ops::Range;

use kiln_core::GridXY;

use crate::Rings;

// No crossings, no self-touch, no spikes, correct winding, in every feature.
pub fn is_valid(rings: &Rings) -> bool {
    let mut segs = Vec::new();
    let mut active = Vec::new();
    rings
        .features
        .iter()
        .all(|f| feature_valid(rings, f.clone(), &mut segs, &mut active))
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

fn feature_valid(rings: &Rings, f: Range<u32>, segs: &mut Vec<Seg>, active: &mut Vec<u32>) -> bool {
    segs.clear();
    for p in f {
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
            if t.min_y <= s.max_y && s.min_y <= t.max_y && conflict(s, t) {
                return false;
            }
            k += 1;
        }
        active.push(i as u32);
    }
    true
}

fn conflict(s: &Seg, t: &Seg) -> bool {
    let meet = meet(s, t);
    if s.ring != t.ring {
        return match meet {
            Meet::Touch(p) => crosses_at(s, t, p),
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

fn meet(s: &Seg, t: &Seg) -> Meet {
    let o1 = orient(s.a, s.b, t.a);
    let o2 = orient(s.a, s.b, t.b);
    let o3 = orient(t.a, t.b, s.a);
    let o4 = orient(t.a, t.b, s.b);
    if o1 == 0 && o2 == 0 {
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
    if o1.signum() * o2.signum() < 0 && o3.signum() * o4.signum() < 0 {
        return Meet::Cross;
    }
    [
        (o1, t.a, s.a, s.b),
        (o2, t.b, s.a, s.b),
        (o3, s.a, t.a, t.b),
        (o4, s.b, t.a, t.b),
    ]
    .into_iter()
    .find(|&(o, p, a, b)| o == 0 && within(a, b, p))
    .map_or(Meet::None, |(_, p, _, _)| Meet::Touch(p))
}

// Two rings that touch at `p` cross there when the second ring's rays lie on both sides of the first's.
fn crosses_at(s: &Seg, t: &Seg, p: GridXY) -> bool {
    let (u, v) = rays(s, p);
    let (q1, q2) = rays(t, p);
    let along = |q| same_dir(q, u) || same_dir(q, v);
    if along(q1) || along(q2) {
        return false;
    }
    let inside = |q| turn_order(u, q, v) == Ordering::Less;
    inside(q1) != inside(q2)
}

fn rays(s: &Seg, p: GridXY) -> ([i64; 2], [i64; 2]) {
    let (u, v) = if p == s.a {
        (s.prev, s.b)
    } else if p == s.b {
        (s.a, s.next)
    } else {
        (s.a, s.b)
    };
    (vector(p, u), vector(p, v))
}

fn within(a: GridXY, b: GridXY, p: GridXY) -> bool {
    a.x.min(b.x) <= p.x && p.x <= a.x.max(b.x) && a.y.min(b.y) <= p.y && p.y <= a.y.max(b.y)
}

fn same_dir(a: [i64; 2], b: [i64; 2]) -> bool {
    cross(a, b) == 0 && dot(a, b) > 0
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

fn orient(a: GridXY, b: GridXY, c: GridXY) -> i128 {
    cross(vector(a, b), vector(a, c))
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
    (0..n)
        .map(|i| {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            a.x as i128 * b.y as i128 - b.x as i128 * a.y as i128
        })
        .sum()
}
