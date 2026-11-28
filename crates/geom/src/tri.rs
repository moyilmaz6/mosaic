use std::cmp::Ordering;
use std::ops::{Mul, Range, Sub};

use kiln_core::GridXY;

use crate::valid::area2;

const NIL: u32 = u32::MAX;
const HASHED: usize = 80;

#[derive(Default)]
pub struct TriScratch {
    nodes: Vec<Node>,
    holes: Vec<u32>,
    ring: Vec<u32>,
    work: Vec<(u32, u8)>,
}

#[derive(Clone, Copy)]
struct Node {
    i: u32,
    x: i64,
    y: i64,
    prev: u32,
    next: u32,
    z: u32,
    prev_z: u32,
    next_z: u32,
}

// Ear clipping of one polygon (`rings[0]` outer, then holes) with holes bridged: appends triangles of `xy` indexes wound (p1-p0) x (p2-p0) > 0; exact below 2^29.
pub fn triangulate(xy: &[GridXY], rings: &[Range<u32>], s: &mut TriScratch, out: &mut Vec<u32>) {
    s.nodes.clear();
    let Some(outer) = rings.first() else {
        return;
    };
    let Some(mut start) = s.linked(xy, outer, true) else {
        return;
    };
    if s.next(start) == s.prev(start) {
        return;
    }
    let vertices: usize = rings.iter().map(|r| r.len()).sum();
    if rings.len() > 1 {
        start = s.eliminate_holes(xy, &rings[1..], start);
    }
    let hash = (vertices > HASHED).then(|| {
        let ring = &xy[outer.start as usize..outer.end as usize];
        let (mut lo, mut hi) = ([i64::MAX; 2], [i64::MIN; 2]);
        for p in ring {
            let p = [i64::from(p.x), i64::from(p.y)];
            lo = [lo[0].min(p[0]), lo[1].min(p[1])];
            hi = [hi[0].max(p[0]), hi[1].max(p[1])];
        }
        let span = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(1) as u64;
        let shift = (64 - span.leading_zeros()).saturating_sub(15);
        Hash { lo, shift }
    });
    s.run(start, hash, out);
}

#[derive(Clone, Copy)]
struct Hash {
    lo: [i64; 2],
    shift: u32,
}

impl Hash {
    fn z(&self, x: i64, y: i64) -> u32 {
        let q = |v: i64, lo: i64| ((v - lo).max(0) >> self.shift).min(0x7fff) as u32;
        spread(q(x, self.lo[0])) | spread(q(y, self.lo[1])) << 1
    }
}

fn spread(mut v: u32) -> u32 {
    v = (v | (v << 8)) & 0x00ff_00ff;
    v = (v | (v << 4)) & 0x0f0f_0f0f;
    v = (v | (v << 2)) & 0x3333_3333;
    (v | (v << 1)) & 0x5555_5555
}

impl TriScratch {
    #[inline]
    fn next(&self, p: u32) -> u32 {
        self.nodes[p as usize].next
    }

    #[inline]
    fn prev(&self, p: u32) -> u32 {
        self.nodes[p as usize].prev
    }

    #[inline]
    fn at(&self, p: u32) -> [i64; 2] {
        let n = &self.nodes[p as usize];
        [n.x, n.y]
    }

    #[inline]
    fn equals(&self, a: u32, b: u32) -> bool {
        self.at(a) == self.at(b)
    }

    #[inline]
    fn area(&self, p: u32, q: u32, r: u32) -> i64 {
        area(self.at(p), self.at(q), self.at(r))
    }

    fn insert(&mut self, i: u32, p: GridXY, last: u32) -> u32 {
        let id = self.nodes.len() as u32;
        let (prev, next) = if last == NIL {
            (id, id)
        } else {
            (last, self.next(last))
        };
        self.nodes.push(Node {
            i,
            x: i64::from(p.x),
            y: i64::from(p.y),
            prev,
            next,
            z: 0,
            prev_z: NIL,
            next_z: NIL,
        });
        if last != NIL {
            self.nodes[next as usize].prev = id;
            self.nodes[last as usize].next = id;
        }
        id
    }

    fn remove(&mut self, p: u32) {
        let n = self.nodes[p as usize];
        self.nodes[n.next as usize].prev = n.prev;
        self.nodes[n.prev as usize].next = n.next;
        if n.prev_z != NIL {
            self.nodes[n.prev_z as usize].next_z = n.next_z;
        }
        if n.next_z != NIL {
            self.nodes[n.next_z as usize].prev_z = n.prev_z;
        }
    }

    fn linked(&mut self, xy: &[GridXY], ring: &Range<u32>, outer: bool) -> Option<u32> {
        let r = ring.start as usize..ring.end as usize;
        let forward = (area2(&xy[r.clone()]) > 0) == outer;
        let mut last = NIL;
        if forward {
            for k in r {
                last = self.insert(k as u32, xy[k], last);
            }
        } else {
            for k in r.rev() {
                last = self.insert(k as u32, xy[k], last);
            }
        }
        if last == NIL {
            return None;
        }
        if self.equals(last, self.next(last)) {
            let next = self.next(last);
            self.remove(last);
            last = next;
        }
        Some(last)
    }

    fn filter(&mut self, start: u32, end: Option<u32>) -> u32 {
        let mut end = end.unwrap_or(start);
        let mut p = start;
        loop {
            let next = self.next(p);
            if self.equals(p, next) || self.area(self.prev(p), p, next) == 0 {
                let prev = self.prev(p);
                self.remove(p);
                p = prev;
                end = prev;
                if p == self.next(p) {
                    break;
                }
                continue;
            }
            p = next;
            if p == end {
                break;
            }
        }
        end
    }

    fn eliminate_holes(&mut self, xy: &[GridXY], holes: &[Range<u32>], mut outer: u32) -> u32 {
        self.holes.clear();
        for ring in holes {
            if let Some(list) = self.linked(xy, ring, false)
                && list != self.next(list)
            {
                let left = self.leftmost(list);
                self.holes.push(left);
            }
        }
        let mut holes = std::mem::take(&mut self.holes);
        holes.sort_by(|&a, &b| {
            let (pa, pb) = (self.at(a), self.at(b));
            pa.cmp(&pb).then_with(|| {
                let (na, nb) = (self.at(self.next(a)), self.at(self.next(b)));
                slope(
                    [na[0] - pa[0], na[1] - pa[1]],
                    [nb[0] - pb[0], nb[1] - pb[1]],
                )
            })
        });
        for &hole in &holes {
            outer = self.eliminate_hole(hole, outer);
        }
        self.holes = holes;
        outer
    }

    fn eliminate_hole(&mut self, hole: u32, outer: u32) -> u32 {
        let Some(bridge) = self.hole_bridge(hole, outer) else {
            return outer;
        };
        let reverse = self.split(bridge, hole);
        self.filter(reverse, Some(self.next(reverse)));
        self.filter(bridge, Some(self.next(bridge)))
    }

    fn leftmost(&self, start: u32) -> u32 {
        let (mut p, mut left) = (start, start);
        loop {
            if self.at(p) < self.at(left) {
                left = p;
            }
            p = self.next(p);
            if p == start {
                return left;
            }
        }
    }

    fn hole_bridge(&self, hole: u32, outer: u32) -> Option<u32> {
        let [hx, hy] = self.at(hole);
        if self.equals(hole, outer) {
            return Some(outer);
        }
        let mut q: Option<(i64, i64)> = None;
        let mut m = NIL;
        let mut p = outer;
        loop {
            let next = self.next(p);
            if self.equals(hole, next) {
                return Some(next);
            }
            let ([px, py], [nx, ny]) = (self.at(p), self.at(next));
            if hy <= py && hy >= ny && ny != py {
                let (num, den) = (-(px * (ny - py) + (hy - py) * (nx - px)), py - ny);
                let left = i128::from(num) <= i128::from(hx) * i128::from(den);
                let beyond = q.is_none_or(|(qn, qd)| {
                    i128::from(num) * i128::from(qd) > i128::from(qn) * i128::from(den)
                });
                if left && beyond {
                    q = Some((num, den));
                    m = if px < nx { p } else { next };
                    if i128::from(num) == i128::from(hx) * i128::from(den) {
                        return Some(m);
                    }
                }
            }
            p = next;
            if p == outer {
                break;
            }
        }
        let (qn, qd) = q?;
        let stop = m;
        let [mx, my] = self.at(m);
        let w = |v: i64| i128::from(v) * i128::from(qd);
        let (a, c) = if hy < my {
            ([w(hx), w(hy)], [i128::from(qn), w(hy)])
        } else {
            ([i128::from(qn), w(hy)], [w(hx), w(hy)])
        };
        let b = [w(mx), w(my)];
        let mut tan_min: Option<(i64, i64)> = None;
        p = m;
        loop {
            let [px, py] = self.at(p);
            if hx >= px && px >= mx && hx != px && in_triangle(a, b, c, [w(px), w(py)]) {
                let tan = ((hy - py).abs(), hx - px);
                let cmp = tan_min.map_or(Ordering::Less, |t| {
                    (i128::from(tan.0) * i128::from(t.1))
                        .cmp(&(i128::from(t.0) * i128::from(tan.1)))
                });
                let [cx, _] = self.at(m);
                if self.locally_inside(p, hole)
                    && (cmp == Ordering::Less
                        || (cmp == Ordering::Equal
                            && (px > cx || (px == cx && self.sector_contains(m, p)))))
                {
                    m = p;
                    tan_min = Some(tan);
                }
            }
            p = self.next(p);
            if p == stop {
                return Some(m);
            }
        }
    }

    fn sector_contains(&self, m: u32, p: u32) -> bool {
        self.area(self.prev(m), m, self.prev(p)) < 0 && self.area(self.next(p), m, self.next(m)) < 0
    }

    fn locally_inside(&self, a: u32, b: u32) -> bool {
        let (prev, next) = (self.prev(a), self.next(a));
        if self.area(prev, a, next) < 0 {
            self.area(a, b, next) >= 0 && self.area(a, prev, b) >= 0
        } else {
            self.area(a, b, prev) < 0 || self.area(a, next, b) < 0
        }
    }

    fn split(&mut self, a: u32, b: u32) -> u32 {
        let (na, nb) = (self.nodes[a as usize], self.nodes[b as usize]);
        let a2 = self.nodes.len() as u32;
        let b2 = a2 + 1;
        let copy = |n: Node| Node {
            prev_z: NIL,
            next_z: NIL,
            z: 0,
            ..n
        };
        self.nodes.push(copy(na));
        self.nodes.push(copy(nb));
        let (an, bp) = (na.next, nb.prev);
        self.nodes[a as usize].next = b;
        self.nodes[b as usize].prev = a;
        self.nodes[a2 as usize].next = an;
        self.nodes[an as usize].prev = a2;
        self.nodes[b2 as usize].next = a2;
        self.nodes[a2 as usize].prev = b2;
        self.nodes[bp as usize].next = b2;
        self.nodes[b2 as usize].prev = bp;
        b2
    }

    fn run(&mut self, start: u32, hash: Option<Hash>, out: &mut Vec<u32>) {
        self.work.clear();
        self.work.push((start, 0));
        while let Some((mut ear, pass)) = self.work.pop() {
            if pass == 0
                && let Some(h) = hash
            {
                self.index(ear, h);
            }
            let mut stop = ear;
            while self.prev(ear) != self.next(ear) {
                let (prev, next) = (self.prev(ear), self.next(ear));
                let is_ear = match hash {
                    Some(h) => self.is_ear_hashed(ear, h),
                    None => self.is_ear(ear),
                };
                if is_ear {
                    out.extend([prev, ear, next].map(|n| self.nodes[n as usize].i));
                    self.remove(ear);
                    ear = self.next(next);
                    stop = ear;
                    continue;
                }
                ear = next;
                if ear == stop {
                    match pass {
                        0 => {
                            let e = self.filter(ear, None);
                            self.work.push((e, 1));
                        }
                        1 => {
                            let e = self.filter(ear, None);
                            let e = self.cure(e, out);
                            self.work.push((e, 2));
                        }
                        _ => self.split_run(ear),
                    }
                    break;
                }
            }
        }
    }

    fn is_ear(&self, ear: u32) -> bool {
        let (a, c) = (self.prev(ear), self.next(ear));
        if self.area(a, ear, c) >= 0 {
            return false;
        }
        let t = [self.at(a), self.at(ear), self.at(c)];
        let (lo, hi) = bbox(&t);
        let mut p = self.next(c);
        while p != a {
            if self.blocks(p, &t, lo, hi) {
                return false;
            }
            p = self.next(p);
        }
        true
    }

    fn is_ear_hashed(&self, ear: u32, h: Hash) -> bool {
        let (a, c) = (self.prev(ear), self.next(ear));
        if self.area(a, ear, c) >= 0 {
            return false;
        }
        let t = [self.at(a), self.at(ear), self.at(c)];
        let (lo, hi) = bbox(&t);
        let (min_z, max_z) = (h.z(lo[0], lo[1]), h.z(hi[0], hi[1]));
        let node = &self.nodes[ear as usize];
        let (mut p, mut n) = (node.prev_z, node.next_z);
        let blocks = |q: u32| q != a && q != c && self.blocks(q, &t, lo, hi);
        while p != NIL
            && self.nodes[p as usize].z >= min_z
            && n != NIL
            && self.nodes[n as usize].z <= max_z
        {
            if blocks(p) || blocks(n) {
                return false;
            }
            p = self.nodes[p as usize].prev_z;
            n = self.nodes[n as usize].next_z;
        }
        while p != NIL && self.nodes[p as usize].z >= min_z {
            if blocks(p) {
                return false;
            }
            p = self.nodes[p as usize].prev_z;
        }
        while n != NIL && self.nodes[n as usize].z <= max_z {
            if blocks(n) {
                return false;
            }
            n = self.nodes[n as usize].next_z;
        }
        true
    }

    fn blocks(&self, p: u32, t: &[[i64; 2]; 3], lo: [i64; 2], hi: [i64; 2]) -> bool {
        let q = self.at(p);
        q[0] >= lo[0]
            && q[0] <= hi[0]
            && q[1] >= lo[1]
            && q[1] <= hi[1]
            && q != t[0]
            && in_triangle(t[0], t[1], t[2], q)
            && self.area(self.prev(p), p, self.next(p)) >= 0
    }

    fn index(&mut self, start: u32, h: Hash) {
        self.ring.clear();
        let mut p = start;
        loop {
            let n = &mut self.nodes[p as usize];
            n.z = h.z(n.x, n.y);
            self.ring.push(p);
            p = n.next;
            if p == start {
                break;
            }
        }
        let nodes = &self.nodes;
        self.ring.sort_by_key(|&p| nodes[p as usize].z);
        for k in 0..self.ring.len() {
            let p = self.ring[k] as usize;
            self.nodes[p].prev_z = if k == 0 { NIL } else { self.ring[k - 1] };
            self.nodes[p].next_z = self.ring.get(k + 1).copied().unwrap_or(NIL);
        }
    }

    fn cure(&mut self, start: u32, out: &mut Vec<u32>) -> u32 {
        let (mut start, mut p) = (start, start);
        loop {
            let (a, next) = (self.prev(p), self.next(p));
            let b = self.next(next);
            if !self.equals(a, b)
                && self.intersects(a, p, next, b)
                && self.locally_inside(a, b)
                && self.locally_inside(b, a)
            {
                if self.area(a, p, b) < 0 {
                    out.extend([a, p, b].map(|n| self.nodes[n as usize].i));
                }
                self.remove(p);
                self.remove(next);
                p = b;
                start = b;
            }
            p = self.next(p);
            if p == start {
                break;
            }
        }
        self.filter(p, None)
    }

    fn split_run(&mut self, start: u32) {
        let mut a = start;
        loop {
            let mut b = self.next(self.next(a));
            while b != self.prev(a) {
                if self.nodes[a as usize].i != self.nodes[b as usize].i && self.valid_diagonal(a, b)
                {
                    let c = self.split(a, b);
                    let a = self.filter(a, Some(self.next(a)));
                    let c = self.filter(c, Some(self.next(c)));
                    self.work.push((c, 0));
                    self.work.push((a, 0));
                    return;
                }
                b = self.next(b);
            }
            a = self.next(a);
            if a == start {
                return;
            }
        }
    }

    fn valid_diagonal(&self, a: u32, b: u32) -> bool {
        let i = |n: u32| self.nodes[n as usize].i;
        let (ib, pa, pb) = (i(b), self.prev(a), self.prev(b));
        i(self.next(a)) != ib
            && i(pa) != ib
            && !self.crosses_ring(a, b)
            && ((self.locally_inside(a, b)
                && self.locally_inside(b, a)
                && self.middle_inside(a, b)
                && (self.area(pa, a, pb) != 0 || self.area(a, pb, b) != 0))
                || (self.equals(a, b)
                    && self.area(pa, a, self.next(a)) > 0
                    && self.area(pb, b, self.next(b)) > 0))
    }

    fn crosses_ring(&self, a: u32, b: u32) -> bool {
        let i = |n: u32| self.nodes[n as usize].i;
        let (ia, ib) = (i(a), i(b));
        let mut p = a;
        loop {
            let next = self.next(p);
            let (ip, inext) = (i(p), i(next));
            if ip != ia && inext != ia && ip != ib && inext != ib && self.intersects(p, next, a, b)
            {
                return true;
            }
            p = next;
            if p == a {
                return false;
            }
        }
    }

    fn intersects(&self, p1: u32, q1: u32, p2: u32, q2: u32) -> bool {
        let (p1, q1, p2, q2) = (self.at(p1), self.at(q1), self.at(p2), self.at(q2));
        let o1 = area(p1, q1, p2).signum();
        let o2 = area(p1, q1, q2).signum();
        let o3 = area(p2, q2, p1).signum();
        let o4 = area(p2, q2, q1).signum();
        (o1 != o2 && o3 != o4)
            || (o1 == 0 && on_segment(p1, p2, q1))
            || (o2 == 0 && on_segment(p1, q2, q1))
            || (o3 == 0 && on_segment(p2, p1, q2))
            || (o4 == 0 && on_segment(p2, q1, q2))
    }

    fn middle_inside(&self, a: u32, b: u32) -> bool {
        let ([ax, ay], [bx, by]) = (self.at(a), self.at(b));
        let (mx, my) = (ax + bx, ay + by);
        let (mut p, mut inside) = (a, false);
        loop {
            let next = self.next(p);
            let ([px, py], [nx, ny]) = (self.at(p), self.at(next));
            if (2 * py > my) != (2 * ny > my) && ny != py {
                let d = ny - py;
                let (lhs, rhs) = ((mx - 2 * px) * d, (nx - px) * (my - 2 * py));
                if (d > 0 && lhs < rhs) || (d < 0 && lhs > rhs) {
                    inside = !inside;
                }
            }
            p = next;
            if p == a {
                return inside;
            }
        }
    }
}

#[inline]
fn area(p: [i64; 2], q: [i64; 2], r: [i64; 2]) -> i64 {
    (q[1] - p[1]) * (r[0] - q[0]) - (q[0] - p[0]) * (r[1] - q[1])
}

fn in_triangle<T: Copy + PartialOrd + Sub<Output = T> + Mul<Output = T>>(
    a: [T; 2],
    b: [T; 2],
    c: [T; 2],
    p: [T; 2],
) -> bool {
    (c[0] - p[0]) * (a[1] - p[1]) >= (a[0] - p[0]) * (c[1] - p[1])
        && (a[0] - p[0]) * (b[1] - p[1]) >= (b[0] - p[0]) * (a[1] - p[1])
        && (b[0] - p[0]) * (c[1] - p[1]) >= (c[0] - p[0]) * (b[1] - p[1])
}

fn on_segment(p: [i64; 2], q: [i64; 2], r: [i64; 2]) -> bool {
    q[0] <= p[0].max(r[0])
        && q[0] >= p[0].min(r[0])
        && q[1] <= p[1].max(r[1])
        && q[1] >= p[1].min(r[1])
}

fn bbox(t: &[[i64; 2]; 3]) -> ([i64; 2], [i64; 2]) {
    let lo = [
        t[0][0].min(t[1][0]).min(t[2][0]),
        t[0][1].min(t[1][1]).min(t[2][1]),
    ];
    let hi = [
        t[0][0].max(t[1][0]).max(t[2][0]),
        t[0][1].max(t[1][1]).max(t[2][1]),
    ];
    (lo, hi)
}

fn slope(a: [i64; 2], b: [i64; 2]) -> Ordering {
    let end = |v: [i64; 2]| {
        if v[1] < 0 {
            Ordering::Less
        } else {
            Ordering::Greater
        }
    };
    match (a[0] == 0, b[0] == 0) {
        (true, true) => a[1].signum().cmp(&b[1].signum()),
        (true, false) => end(a),
        (false, true) => end(b).reverse(),
        (false, false) => {
            (i128::from(a[1]) * i128::from(b[0])).cmp(&(i128::from(b[1]) * i128::from(a[0])))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RingGroups, Rings, Status, UnionScratch, union};

    // Lost area passes every other check.
    #[test]
    fn triangles_cover_the_polygon_area_exactly() {
        let mut seed: u64 = 0x5851_f42d_4c95_7f2d;
        let mut rng = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let (mut s, mut us, mut out, mut status) = (
            TriScratch::default(),
            UnionScratch::default(),
            Rings::default(),
            Vec::new(),
        );
        let mut triangles = Vec::new();
        let mut polygons = 0;
        for _ in 0..3000 {
            let mut groups = RingGroups::default();
            for _ in 0..1 + rng() % 4 {
                let x0 = groups.rings.xy.len() as u32;
                let n = 3 + rng() % 9;
                let step = [1, 4, 16][(rng() % 3) as usize];
                groups.rings.xy.extend((0..n).map(|_| GridXY {
                    x: step * (rng() % 9) as i32,
                    y: step * (rng() % 9) as i32,
                }));
                let r = groups.rings.rings.len() as u32;
                groups.rings.rings.push(x0..groups.rings.xy.len() as u32);
                groups.rings.polygons.push(r..r + 1);
            }
            groups
                .rings
                .features
                .push(0..groups.rings.polygons.len() as u32);
            groups.groups.push(0..1);
            union(&groups, true, None, &mut us, &mut out, &mut status);
            if !matches!(status[0], Status::Done | Status::Moved) {
                continue;
            }
            for p in out.features[0].clone() {
                let rings = &out.rings[out.polygons[p as usize].start as usize
                    ..out.polygons[p as usize].end as usize];
                triangles.clear();
                triangulate(&out.xy, rings, &mut s, &mut triangles);
                let area: i128 = rings
                    .iter()
                    .enumerate()
                    .map(|(k, r)| {
                        let a = area2(&out.xy[r.start as usize..r.end as usize]).abs();
                        if k == 0 { a } else { -a }
                    })
                    .sum();
                let covered: i128 = triangles
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|t| area2(&t.map(|k| out.xy[k as usize])))
                    .sum();
                assert_eq!(covered, area, "{rings:?} of {:?}", out.xy);
                polygons += 1;
            }
        }
        assert!(polygons > 1000);
    }
}
