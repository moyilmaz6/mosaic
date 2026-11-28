use std::ops::Range;

use kiln_core::GridXY;

use crate::valid::{SMALL, Wide, area2, orient};

const NIL: u32 = u32::MAX;

#[derive(Default)]
pub struct TriScratch {
    order: Vec<(i32, i32, u32, u32)>,
    id: Vec<u32>,
    points: Vec<GridXY>,
    index: Vec<u32>,
    first: Vec<u32>,
    down: Vec<(u32, bool)>,
    active: Vec<Edge>,
    leaving: Vec<Edge>,
    links: Vec<Link>,
}

#[derive(Clone, Copy)]
struct Edge {
    top: u32,
    bot: u32,
    right_in: bool,
    front: Front,
}

#[derive(Clone, Copy)]
struct Front {
    head: u32,
    tail: u32,
}

const NO_FRONT: Front = Front {
    head: NIL,
    tail: NIL,
};

#[derive(Clone, Copy)]
struct Link {
    p: u32,
    prev: u32,
    next: u32,
}

// One polygon (`rings[0]` outer with area2 > 0, then holes) on its own distinct points: appends triangles of `xy` indexes wound (p1-p0) x (p2-p0) > 0 and returns true, or returns false with `out` unchanged when rings cross, overlap, or are wound or nested wrongly.
pub fn triangulate(
    xy: &[GridXY],
    rings: &[Range<u32>],
    s: &mut TriScratch,
    out: &mut Vec<u32>,
) -> bool {
    let Some(small) = s.points(xy, rings) else {
        return false;
    };
    let mark = out.len();
    let done = if small {
        s.sweep::<i64>(out)
    } else {
        s.sweep::<i128>(out)
    };
    if !done {
        out.truncate(mark);
    }
    done
}

impl TriScratch {
    fn points(&mut self, xy: &[GridXY], rings: &[Range<u32>]) -> Option<bool> {
        let TriScratch {
            order,
            id,
            points,
            index,
            first,
            down,
            ..
        } = self;
        order.clear();
        let mut small = true;
        for (k, r) in rings.iter().enumerate() {
            let ring = &xy[r.start as usize..r.end as usize];
            let area = area2(ring);
            if area == 0 || (k == 0) != (area > 0) {
                return None;
            }
            for (i, p) in r.clone().zip(ring) {
                small &= p.x.unsigned_abs() < SMALL && p.y.unsigned_abs() < SMALL;
                order.push((p.y, p.x, order.len() as u32, i));
            }
        }
        order.sort_unstable_by_key(|&(y, x, ..)| (y, x));
        id.clear();
        id.resize(order.len(), 0);
        points.clear();
        index.clear();
        for &(y, x, k, i) in order.iter() {
            let p = GridXY { x, y };
            if points.last() != Some(&p) {
                points.push(p);
                index.push(i);
            }
            id[k as usize] = points.len() as u32 - 1;
        }
        let n = points.len();
        first.clear();
        first.resize(n + 2, 0);
        for (a, b) in ring_edges(id, rings) {
            first[a.min(b) as usize + 2] += 1;
        }
        for p in 1..n + 2 {
            first[p] += first[p - 1];
        }
        down.clear();
        down.resize(first[n + 1] as usize, (0, false));
        for (a, b) in ring_edges(id, rings) {
            let at = &mut first[a.min(b) as usize + 1];
            down[*at as usize] = (a.max(b), a > b);
            *at += 1;
        }
        Some(small)
    }

    fn sweep<T: Wide>(&mut self, out: &mut Vec<u32>) -> bool {
        let TriScratch {
            points,
            index,
            first,
            down,
            active,
            leaving,
            links,
            ..
        } = self;
        let points = &points[..];
        active.clear();
        links.clear();
        let mut fronts = Fronts {
            links,
            points,
            index,
            out,
        };
        let zero = T::default();
        let at = |p: u32| points[p as usize];
        let side = |e: &Edge, v: GridXY| orient::<T>(at(e.top), at(e.bot), v);
        for p in 0..points.len() as u32 {
            let v = at(p);
            let lo = active.partition_point(|e| side(e, v) < zero);
            let hi = lo
                + active[lo..]
                    .iter()
                    .take_while(|e| side(e, v) == zero)
                    .count();
            leaving.clear();
            let starts = &down[first[p as usize] as usize..first[p as usize + 1] as usize];
            leaving.extend(starts.iter().map(|&(bot, right_in)| Edge {
                top: p,
                bot,
                right_in,
                front: NO_FRONT,
            }));
            leaving.extend(active[lo..hi].iter().filter(|e| e.bot != p).map(|e| Edge {
                top: p,
                front: NO_FRONT,
                ..*e
            }));
            if lo == hi && leaving.is_empty() {
                return false;
            }
            leaving.sort_unstable_by(|a, b| orient::<T>(v, at(a.bot), at(b.bot)).cmp(&zero));
            if leaving
                .windows(2)
                .any(|w| orient::<T>(v, at(w[0].bot), at(w[1].bot)) == zero)
            {
                return false;
            }
            let left_in = lo > 0 && active[lo - 1].right_in;
            let right_in = hi < active.len() && !active[hi].right_in;
            let mut inside = left_in;
            for e in leaving.iter() {
                if e.right_in == inside {
                    return false;
                }
                inside = e.right_in;
            }
            if inside != right_in {
                return false;
            }
            if lo < hi {
                for e in &active[lo..hi - 1] {
                    if e.right_in {
                        let f = fronts.push_back(e.front, p);
                        let f = fronts.clip_back::<T>(f);
                        if !fronts.closed(f) {
                            return false;
                        }
                    }
                }
                let left = left_in.then(|| {
                    let f = fronts.push_back(active[lo - 1].front, p);
                    fronts.clip_back::<T>(f)
                });
                let right = active[hi - 1].right_in.then(|| {
                    let f = fronts.push_front(active[hi - 1].front, p);
                    fronts.clip_front::<T>(f)
                });
                match (leaving.last_mut(), left, right) {
                    (None, Some(l), Some(r)) => active[lo - 1].front = fronts.join(l, r),
                    (last, l, r) => {
                        if let Some(l) = l {
                            active[lo - 1].front = l;
                        }
                        if let (Some(last), Some(r)) = (last, r) {
                            last.front = r;
                        }
                    }
                }
            } else if left_in {
                let (a, b) = fronts.split::<T>(active[lo - 1].front, p);
                active[lo - 1].front = a;
                if let Some(last) = leaving.last_mut() {
                    last.front = b;
                }
            }
            let k = leaving.len();
            for e in leaving.iter_mut().take(k.saturating_sub(1)) {
                if e.right_in {
                    e.front = fronts.single(p);
                }
            }
            active.splice(lo..hi, leaving.drain(..));
            let crossed = |i: usize| {
                i > 0 && i < active.len() && crosses::<T>(points, &active[i - 1], &active[i])
            };
            if crossed(lo) || (k > 0 && crossed(lo + k)) {
                return false;
            }
        }
        active.is_empty()
    }
}

fn ring_edges<'a>(id: &'a [u32], rings: &'a [Range<u32>]) -> impl Iterator<Item = (u32, u32)> + 'a {
    rings
        .iter()
        .scan(0, |start, r| {
            let ids = *start..*start + r.len();
            *start = ids.end;
            Some(&id[ids])
        })
        .flat_map(|ids| (0..ids.len()).map(move |j| (ids[j], ids[(j + 1) % ids.len()])))
        .filter(|(a, b)| a != b)
}

fn crosses<T: Wide>(points: &[GridXY], e: &Edge, f: &Edge) -> bool {
    let at = |p: u32| points[p as usize];
    let (a, b, c, d) = (at(e.top), at(e.bot), at(f.top), at(f.bot));
    let (o1, o2) = (orient::<T>(a, b, c), orient::<T>(a, b, d));
    let zero = T::default();
    if o1 == zero && o2 == zero {
        return e.top.max(f.top) < e.bot.min(f.bot);
    }
    opposite(o1, o2) && opposite(orient::<T>(c, d, a), orient::<T>(c, d, b))
}

fn opposite<T: Wide>(a: T, b: T) -> bool {
    let zero = T::default();
    (a < zero && b > zero) || (a > zero && b < zero)
}

struct Fronts<'a> {
    links: &'a mut Vec<Link>,
    points: &'a [GridXY],
    index: &'a [u32],
    out: &'a mut Vec<u32>,
}

impl Fronts<'_> {
    fn link(&mut self, p: u32, prev: u32, next: u32) -> u32 {
        self.links.push(Link { p, prev, next });
        self.links.len() as u32 - 1
    }

    fn at(&self, l: u32) -> GridXY {
        self.points[self.links[l as usize].p as usize]
    }

    fn prev(&self, l: u32) -> u32 {
        self.links[l as usize].prev
    }

    fn next(&self, l: u32) -> u32 {
        self.links[l as usize].next
    }

    fn single(&mut self, p: u32) -> Front {
        let l = self.link(p, NIL, NIL);
        Front { head: l, tail: l }
    }

    fn push_back(&mut self, f: Front, p: u32) -> Front {
        let l = self.link(p, f.tail, NIL);
        self.links[f.tail as usize].next = l;
        Front { tail: l, ..f }
    }

    fn push_front(&mut self, f: Front, p: u32) -> Front {
        let l = self.link(p, NIL, f.head);
        self.links[f.head as usize].prev = l;
        Front { head: l, ..f }
    }

    fn closed(&self, f: Front) -> bool {
        let second = self.next(f.head);
        second == NIL || self.next(second) == NIL
    }

    fn ear<T: Wide>(&mut self, a: u32, b: u32, c: u32) -> bool {
        if orient::<T>(self.at(a), self.at(b), self.at(c)) <= T::default() {
            return false;
        }
        let p = |l: u32| self.index[self.links[l as usize].p as usize];
        let t = [p(a), p(b), p(c)];
        self.out.extend(t);
        self.links[a as usize].next = c;
        self.links[c as usize].prev = a;
        true
    }

    fn clip_back<T: Wide>(&mut self, f: Front) -> Front {
        loop {
            let b = self.prev(f.tail);
            if b == NIL {
                return f;
            }
            let a = self.prev(b);
            if a == NIL || !self.ear::<T>(a, b, f.tail) {
                return f;
            }
        }
    }

    fn clip_front<T: Wide>(&mut self, f: Front) -> Front {
        loop {
            let b = self.next(f.head);
            if b == NIL {
                return f;
            }
            let c = self.next(b);
            if c == NIL || !self.ear::<T>(f.head, b, c) {
                return f;
            }
        }
    }

    fn join(&mut self, l: Front, r: Front) -> Front {
        let after = self.next(r.head);
        if after == NIL {
            return l;
        }
        self.links[l.tail as usize].next = after;
        self.links[after as usize].prev = l.tail;
        Front {
            head: l.head,
            tail: r.tail,
        }
    }

    fn split<T: Wide>(&mut self, f: Front, p: u32) -> (Front, Front) {
        let (mut m, mut l) = (f.head, f.head);
        while l != NIL {
            if self.links[l as usize].p >= self.links[m as usize].p {
                m = l;
            }
            l = self.next(l);
        }
        let rest = self.next(m);
        let end = self.link(p, m, NIL);
        self.links[m as usize].next = end;
        let start = self.link(p, NIL, NIL);
        let copy = self.link(self.links[m as usize].p, start, rest);
        self.links[start as usize].next = copy;
        let tail = if rest == NIL {
            copy
        } else {
            self.links[rest as usize].prev = copy;
            f.tail
        };
        let a = self.clip_back::<T>(Front {
            head: f.head,
            tail: end,
        });
        let b = self.clip_front::<T>(Front { head: start, tail });
        (a, b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{RingGroups, Rings, Status, UnionScratch, union};

    fn on_open(a: GridXY, b: GridXY, p: GridXY) -> bool {
        p != a
            && p != b
            && orient::<i64>(a, b, p) == 0
            && (a.x.min(b.x)..=a.x.max(b.x)).contains(&p.x)
            && (a.y.min(b.y)..=a.y.max(b.y)).contains(&p.y)
    }

    fn exact(xy: &[GridXY], rings: &[Range<u32>], triangles: &[u32]) -> Result<(), String> {
        let t = |k: u32| xy[k as usize];
        if let Some(bad) = triangles
            .as_chunks::<3>()
            .0
            .iter()
            .find(|q| orient::<i64>(t(q[0]), t(q[1]), t(q[2])) <= 0)
        {
            return Err(format!("triangle {:?} is not positive", bad.map(t)));
        }
        let mut all: Vec<GridXY> = rings
            .iter()
            .flat_map(|r| xy[r.start as usize..r.end as usize].iter().copied())
            .collect();
        all.sort_unstable();
        all.dedup();
        let mut net: Vec<((GridXY, GridXY), i64)> = Vec::new();
        let mut add = |a: GridXY, b: GridXY, w: i64| {
            net.push(if a < b { ((a, b), w) } else { ((b, a), -w) });
        };
        for r in rings {
            let ring = &xy[r.start as usize..r.end as usize];
            for i in 0..ring.len() {
                let (a, b) = (ring[i], ring[(i + 1) % ring.len()]);
                let mut on: Vec<GridXY> =
                    all.iter().copied().filter(|&p| on_open(a, b, p)).collect();
                on.sort_unstable_by_key(|p| (p.x - a.x).abs() + (p.y - a.y).abs());
                let mut prev = a;
                for p in on.into_iter().chain([b]).filter(|&p| p != a) {
                    add(prev, p, -1);
                    prev = p;
                }
            }
        }
        for q in triangles.as_chunks::<3>().0 {
            for i in 0..3 {
                add(t(q[i]), t(q[(i + 1) % 3]), 1);
            }
        }
        net.sort_unstable_by_key(|e| e.0);
        let mut i = 0;
        while i < net.len() {
            let j = i + net[i..].iter().take_while(|e| e.0 == net[i].0).count();
            let sum: i64 = net[i..j].iter().map(|e| e.1).sum();
            if sum != 0 {
                return Err(format!("boundary differs on {:?} by {sum}", net[i].0));
            }
            i = j;
        }
        Ok(())
    }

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
        let g = |x: i32, y: i32| GridXY { x, y };
        let outer = [g(6197, 1460), g(6181, 1452), g(6181, 1448), g(6210, 1442)];
        let holes = [
            [g(6193, 1452), g(6196, 1453), g(6200, 1452), g(6196, 1452)],
            [g(6196, 1452), g(6198, 1451), g(6201, 1451), g(6198, 1450)],
        ];
        let xy: Vec<GridXY> = outer
            .into_iter()
            .chain(holes.into_iter().flatten())
            .collect();
        assert!(triangulate(
            &xy,
            &[0..4, 4..8, 8..12],
            &mut s,
            &mut triangles
        ));
        assert_eq!(exact(&xy, &[0..4, 4..8, 8..12], &triangles), Ok(()));
        let mut polygons = 0;
        for case in 0..6000 {
            let holed = case % 2 == 1;
            let mut groups = RingGroups::default();
            if holed {
                groups
                    .rings
                    .xy
                    .extend([g(0, 0), g(64, 0), g(64, 64), g(0, 64)]);
                groups.rings.rings.push(0..4);
                groups.rings.polygons.push(0..1);
            }
            for _ in 0..1 + rng() % 4 {
                let x0 = groups.rings.xy.len();
                let n = 3 + rng() % 9;
                let step = [1, 4, 8][(rng() % 3) as usize];
                groups.rings.xy.extend((0..n).map(|_| GridXY {
                    x: step * (rng() % 9) as i32,
                    y: step * (rng() % 9) as i32,
                }));
                if holed && area2(&groups.rings.xy[x0..]) > 0 {
                    groups.rings.xy[x0..].reverse();
                }
                let r = groups.rings.rings.len() as u32;
                groups
                    .rings
                    .rings
                    .push(x0 as u32..groups.rings.xy.len() as u32);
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
                assert!(
                    triangulate(&out.xy, rings, &mut s, &mut triangles),
                    "{rings:?} of {:?}",
                    out.xy
                );
                assert_eq!(
                    exact(&out.xy, rings, &triangles),
                    Ok(()),
                    "{rings:?} of {:?}",
                    out.xy
                );
                polygons += 1;
            }
        }
        assert!(polygons > 2000);
        let mut accepted = 0;
        for _ in 0..20_000 {
            let mut xy = Vec::new();
            let mut rings = Vec::new();
            for k in 0..1 + rng() % 3 {
                let x0 = xy.len();
                xy.extend((0..3 + rng() % 6).map(|_| GridXY {
                    x: (rng() % 7) as i32,
                    y: (rng() % 7) as i32,
                }));
                if (k == 0) != (area2(&xy[x0..]) > 0) {
                    xy[x0..].reverse();
                }
                rings.push(x0 as u32..xy.len() as u32);
            }
            triangles.clear();
            triangles.push(u32::MAX);
            if triangulate(&xy, &rings, &mut s, &mut triangles) {
                assert_eq!(
                    exact(&xy, &rings, &triangles[1..]),
                    Ok(()),
                    "{rings:?} of {xy:?}"
                );
                accepted += 1;
            } else {
                assert_eq!(triangles, [u32::MAX]);
            }
        }
        assert!(accepted > 1500);
    }
}
