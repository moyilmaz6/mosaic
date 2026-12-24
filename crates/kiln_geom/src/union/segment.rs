use std::cmp::Ordering;

use kiln_core::{GridRect, GridXY};

use super::key;
use crate::valid::Wide;

#[derive(Clone, Copy, Debug)]
pub(super) struct Seg {
    pub(super) p: GridXY,
    pub(super) q: GridXY,
    pub(super) w: i32,
    pub(super) dirty: bool,
}

pub(super) fn seg_key(s: &Seg) -> u128 {
    (u128::from(key(s.p)) << 64) | u128::from(key(s.q))
}

pub(super) fn contains<T: Wide>(shell: &[GridXY], ring: &[GridXY]) -> bool {
    ring.iter()
        .find_map(|&p| locate::<T>(shell, p))
        .unwrap_or(false)
}

fn locate<T: Wide>(ring: &[GridXY], p: GridXY) -> Option<bool> {
    let zero = T::default();
    let mut inside = false;
    for (i, &a) in ring.iter().enumerate() {
        let b = ring[(i + 1) % ring.len()];
        let o = orient::<T>(a, b, p);
        if o == zero && a.min(b) <= p && p <= a.max(b) {
            return None;
        }
        if (a.y > p.y) != (b.y > p.y) && (o > zero) == (b.y > a.y) {
            inside = !inside;
        }
    }
    Some(inside)
}

pub(super) fn seg(a: GridXY, b: GridXY, w: i32) -> Seg {
    if a < b {
        Seg {
            p: a,
            q: b,
            w,
            dirty: true,
        }
    } else {
        Seg {
            p: b,
            q: a,
            w: -w,
            dirty: true,
        }
    }
}

pub(super) fn bounds(s: &Seg) -> (GridXY, GridXY) {
    (
        GridXY {
            x: s.p.x,
            y: s.p.y.min(s.q.y),
        },
        GridXY {
            x: s.q.x,
            y: s.p.y.max(s.q.y),
        },
    )
}

pub(super) fn cancel(segs: &mut Vec<Seg>) {
    let mut n = 0;
    for i in 0..segs.len() {
        let s = segs[i];
        if n > 0 && segs[n - 1].p == s.p && segs[n - 1].q == s.q {
            segs[n - 1].w += s.w;
            segs[n - 1].dirty |= s.dirty;
        } else {
            segs[n] = s;
            n += 1;
        }
    }
    segs.truncate(n);
    segs.retain(|s| s.w != 0);
}

pub(super) fn split_pair<T: Wide>(
    s: &Seg,
    t: &Seg,
    i: u32,
    j: u32,
    keep: Option<GridRect>,
    out: &mut Vec<(u32, GridXY)>,
) -> bool {
    let zero = T::default();
    let (o1, o2) = (orient::<T>(s.p, s.q, t.p), orient::<T>(s.p, s.q, t.q));
    let (o3, o4) = (orient::<T>(t.p, t.q, s.p), orient::<T>(t.p, t.q, s.q));
    let within = |a: &Seg, x: GridXY| a.p < x && x < a.q;
    if o1 == zero && o2 == zero {
        for (a, b, k) in [(s, t, i), (t, s, j)] {
            for x in [b.p, b.q] {
                if within(a, x) {
                    out.push((k, x));
                }
            }
        }
        return false;
    }
    for (a, x, o, k) in [
        (s, t.p, o1, i),
        (s, t.q, o2, i),
        (t, s.p, o3, j),
        (t, s.q, o4, j),
    ] {
        if o == zero && within(a, x) {
            out.push((k, x));
        }
    }
    let apart = |a: T, b: T| (a < zero && b > zero) || (a > zero && b < zero);
    if !(apart(o1, o2) && apart(o3, o4)) {
        return false;
    }
    let (r, exact) = crossing(s, t, keep);
    out.push((i, r));
    out.push((j, r));
    !exact
}

fn crossing(s: &Seg, t: &Seg, keep: Option<GridRect>) -> (GridXY, bool) {
    let (d, e) = (sub::<i128>(s.q, s.p), sub::<i128>(t.q, t.p));
    let (mut den, mut num) = (cross(d, e), cross(sub(t.p, s.p), e));
    if den < 0 {
        (den, num) = (-den, -num);
    }
    let at = |o: i32, v: i128, lo: Option<i32>, hi: Option<i32>| {
        let n = i128::from(o) * den + v * num;
        let r = (2 * n + den).div_euclid(2 * den) as i32;
        match (lo, hi) {
            (Some(lo), _) if r == lo && n > i128::from(lo) * den => lo + 1,
            (_, Some(hi)) if r == hi && n < i128::from(hi) * den => hi - 1,
            _ => r,
        }
    };
    let r = GridXY {
        x: at(s.p.x, d.0, keep.map(|k| k.min_x), keep.map(|k| k.max_x)),
        y: at(s.p.y, d.1, keep.map(|k| k.min_y), keep.map(|k| k.max_y)),
    };
    (r, (d.0 * num) % den == 0 && (d.1 * num) % den == 0)
}

pub(super) fn snaps<T: Wide>(s: &Seg, h: GridXY, keep: Option<GridRect>) -> bool {
    if !passes::<T>(s, h) {
        return false;
    }
    let Some(k) = keep else {
        return true;
    };
    let on_x = |x: i32| h.x == x && s.p.x == x && s.q.x == x;
    let on_y = |y: i32| h.y == y && s.p.y == y && s.q.y == y;
    let edge = h.x == k.min_x || h.x == k.max_x || h.y == k.min_y || h.y == k.max_y;
    !edge || on_x(k.min_x) || on_x(k.max_x) || on_y(k.min_y) || on_y(k.max_y)
}

pub(super) fn passes<T: Wide>(s: &Seg, c: GridXY) -> bool {
    let (zero, one, two) = (T::default(), T::from(1), T::from(2));
    let dbl = |p: GridXY| (two * T::from(p.x), two * T::from(p.y));
    let (p, q) = (dbl(s.p), dbl(s.q));
    let (x0, y0) = (two * T::from(c.x) - one, two * T::from(c.y) - one);
    let (x1, y1) = (x0 + two, y0 + two);
    if p.0.max(q.0) < x0 || p.0.min(q.0) > x1 || p.1.max(q.1) < y0 || p.1.min(q.1) > y1 {
        return false;
    }
    let side = |x: T, y: T| cross((q.0 - p.0, q.1 - p.1), (x - p.0, y - p.1)).cmp(&zero);
    let o = [side(x0, y0), side(x1, y0), side(x1, y1), side(x0, y1)];
    (o.contains(&Ordering::Greater) && o.contains(&Ordering::Less)) || o[0].is_eq()
}

pub(super) fn along<T: Wide>(s: &Seg, r: GridXY) -> T {
    let (d, v) = (sub::<T>(s.q, s.p), sub::<T>(r, s.p));
    d.0 * v.0 + d.1 * v.1
}

pub(super) fn sub<T: Wide>(a: GridXY, b: GridXY) -> (T, T) {
    (T::from(a.x) - T::from(b.x), T::from(a.y) - T::from(b.y))
}

fn cross<T: Wide>(a: (T, T), b: (T, T)) -> T {
    a.0 * b.1 - a.1 * b.0
}

pub(super) fn orient<T: Wide>(a: GridXY, b: GridXY, c: GridXY) -> T {
    cross(sub(b, a), sub(c, a))
}

pub(super) fn angle<T: Wide>(a: (T, T), b: (T, T)) -> Ordering {
    let zero = T::default();
    let half = |d: (T, T)| d.0 < zero || (d.0 == zero && d.1 < zero);
    half(a).cmp(&half(b)).then_with(|| zero.cmp(&cross(a, b)))
}
