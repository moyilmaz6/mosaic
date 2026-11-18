use std::cmp::Ordering;
use std::ops::Range;

use kiln_core::GridXY;
use kiln_core::report::Counters;

use crate::{RingGroups, Rings, is_valid};

const MAX_ROUNDS: usize = 64;
const NONE: u32 = u32::MAX;
const UNSET: i32 = i32::MIN;

// One output feature per group, in group order; a result still invalid is dropped and counted.
pub fn union(groups: &RingGroups, out: &mut Rings, counters: &mut Counters) {
    out.clear();
    let mut work = Work::default();
    for group in &groups.groups {
        work.one.clear();
        let built = work.group(&groups.rings, group.clone());
        let start = out.polygons.len() as u32;
        if !built {
            *counters.entry("dropped.invalid_after_union").or_default() += 1;
        } else if work.one.polygons.is_empty() {
            *counters.entry("dropped.degenerate").or_default() += 1;
        } else if !is_valid(&work.one) {
            *counters.entry("dropped.invalid_after_union").or_default() += 1;
        } else {
            append(&work.one, out);
        }
        out.features.push(start..out.polygons.len() as u32);
    }
}

fn append(src: &Rings, dst: &mut Rings) {
    let (x0, r0) = (dst.xy.len() as u32, dst.rings.len() as u32);
    dst.xy.extend_from_slice(&src.xy);
    dst.rings
        .extend(src.rings.iter().map(|r| r.start + x0..r.end + x0));
    dst.polygons
        .extend(src.polygons.iter().map(|p| p.start + r0..p.end + r0));
}

#[derive(Clone, Copy, Debug)]
struct Seg {
    p: GridXY,
    q: GridXY,
    w: i32,
    dirty: bool,
}

#[derive(Clone, Debug)]
struct Loop {
    xy: Range<u32>,
    walk: u32,
    area: i128,
    lo: GridXY,
    hi: GridXY,
}

#[derive(Default)]
struct Work {
    segs: Vec<Seg>,
    next: Vec<Seg>,
    splits: Vec<(u32, GridXY)>,
    grid: Grid,
    hot: Vec<GridXY>,
    hot_grid: Grid,
    pts: Vec<GridXY>,
    ends: Vec<[u32; 2]>,
    adj: Vec<u32>,
    adj_start: Vec<u32>,
    slot: Vec<u32>,
    left: Vec<i32>,
    first: Vec<i32>,
    seen: Vec<bool>,
    queue: Vec<u32>,
    fill: Vec<u32>,
    used: Vec<bool>,
    path: Vec<[u32; 2]>,
    stack: Vec<[u32; 2]>,
    edge_loop: Vec<u32>,
    hits: Vec<u32>,
    at: Vec<u32>,
    deg: Vec<u8>,
    walk_shell: Vec<u32>,
    holes: Vec<(u32, u32)>,
    loops: Vec<Loop>,
    xy: Vec<GridXY>,
    one: Rings,
}

impl Work {
    fn group(&mut self, rings: &Rings, group: Range<u32>) -> bool {
        self.gather(rings, group);
        cancel(&mut self.segs);
        if !self.node() {
            return false;
        }
        self.graph();
        self.windings() && self.trace() && self.assemble()
    }

    fn gather(&mut self, rings: &Rings, group: Range<u32>) {
        self.segs.clear();
        for f in group {
            for p in rings.features[f as usize].clone() {
                for r in rings.polygons[p as usize].clone() {
                    let ring = &rings.xy[span(&rings.rings[r as usize])];
                    for (i, &a) in ring.iter().enumerate() {
                        let b = ring[(i + 1) % ring.len()];
                        if a != b {
                            self.segs.push(seg(a, b, 1));
                        }
                    }
                }
            }
        }
    }

    fn node(&mut self) -> bool {
        for round in 0..MAX_ROUNDS {
            if self.segs.is_empty() {
                return true;
            }
            let segs = &self.segs;
            self.grid.build(segs.len(), |i| bounds(&segs[i]));
            self.splits.clear();
            for cell in 0..self.grid.cells() {
                let items = self.grid.items(cell);
                for (k, &i) in items.iter().enumerate() {
                    for &j in &items[k + 1..] {
                        let (s, t) = (&segs[i as usize], &segs[j as usize]);
                        if !(s.dirty || t.dirty) {
                            continue;
                        }
                        let ((sa, sb), (ta, tb)) = (bounds(s), bounds(t));
                        if sa.x > tb.x || ta.x > sb.x || sa.y > tb.y || ta.y > sb.y {
                            continue;
                        }
                        if self.grid.cell(sa.x.max(ta.x), sa.y.max(ta.y)) == cell {
                            split_pair(s, t, i, j, &mut self.splits);
                        }
                    }
                }
            }
            if round == 0 {
                self.snap();
            }
            if !self.resplit() {
                return true;
            }
            cancel(&mut self.segs);
        }
        false
    }

    fn snap(&mut self) {
        let Work {
            segs,
            splits,
            hot,
            hot_grid,
            ..
        } = self;
        hot.clear();
        hot.extend(splits.iter().map(|s| s.1));
        hot.extend(segs.iter().flat_map(|s| [s.p, s.q]));
        hot.sort_unstable();
        hot.dedup();
        hot_grid.build(hot.len(), |i| (hot[i], hot[i]));
        splits.clear();
        for (i, s) in segs.iter().enumerate() {
            for c in hot_grid.cover(bounds(s)) {
                for &k in hot_grid.items(c) {
                    let h = hot[k as usize];
                    if h != s.p && h != s.q && passes(s, h) {
                        splits.push((i as u32, h));
                    }
                }
            }
        }
    }

    fn resplit(&mut self) -> bool {
        let segs = &self.segs;
        self.splits.sort_unstable_by(|a, b| {
            let s = &segs[a.0 as usize];
            a.0.cmp(&b.0)
                .then_with(|| along(s, a.1).cmp(&along(s, b.1)))
                .then(a.1.cmp(&b.1))
        });
        self.next.clear();
        let mut changed = false;
        let mut k = 0;
        for (i, s) in segs.iter().enumerate() {
            let mut a = s.p;
            let mut cut = false;
            while let Some(&(_, r)) = self.splits.get(k).filter(|x| x.0 as usize == i) {
                k += 1;
                if r != a && r != s.q {
                    self.next.push(seg(a, r, s.w));
                    a = r;
                    cut = true;
                }
            }
            self.next.push(Seg {
                dirty: cut,
                ..seg(a, s.q, s.w)
            });
            changed |= cut;
        }
        std::mem::swap(&mut self.segs, &mut self.next);
        changed
    }

    fn graph(&mut self) {
        self.pts.clear();
        self.pts.extend(self.segs.iter().flat_map(|s| [s.p, s.q]));
        self.pts.sort_unstable();
        self.pts.dedup();
        let pts = &self.pts;
        let id = |p: GridXY| pts.binary_search(&p).unwrap_or_default() as u32;
        self.ends.clear();
        self.ends
            .extend(self.segs.iter().map(|s| [id(s.p), id(s.q)]));
        let ends = &self.ends;
        self.adj.clear();
        self.adj.extend(0..2 * ends.len() as u32);
        self.adj.sort_unstable_by(|&a, &b| {
            from(ends, a)
                .cmp(&from(ends, b))
                .then_with(|| angle(dir(pts, ends, a), dir(pts, ends, b)))
        });
        self.adj_start.clear();
        self.adj_start.resize(pts.len() + 1, 0);
        for &h in &self.adj {
            self.adj_start[from(ends, h) as usize + 1] += 1;
        }
        for v in 1..self.adj_start.len() {
            self.adj_start[v] += self.adj_start[v - 1];
        }
        self.slot.clear();
        self.slot.resize(self.adj.len(), 0);
        for (k, &h) in self.adj.iter().enumerate() {
            self.slot[h as usize] = k as u32;
        }
    }

    fn out_weight(&self, h: u32) -> i32 {
        let w = self.segs[h as usize / 2].w;
        if h.is_multiple_of(2) { w } else { -w }
    }

    fn windings(&mut self) -> bool {
        let nv = self.pts.len();
        self.left.clear();
        self.left.resize(self.segs.len(), UNSET);
        self.first.clear();
        self.first.resize(nv, 0);
        self.seen.clear();
        self.seen.resize(nv, false);
        self.queue.clear();
        for v in 0..nv {
            if self.seen[v] {
                continue;
            }
            self.seen[v] = true;
            self.first[v] = self.west(v);
            self.queue.push(v as u32);
            while let Some(u) = self.queue.pop() {
                let u = u as usize;
                let mut r = self.first[u];
                for k in self.adj_start[u]..self.adj_start[u + 1] {
                    let h = self.adj[k as usize];
                    let e = h as usize / 2;
                    let l = r + self.out_weight(h);
                    let left = if h.is_multiple_of(2) { l } else { r };
                    if self.left[e] != UNSET && self.left[e] != left {
                        return false;
                    }
                    self.left[e] = left;
                    r = l;
                    let n = to(&self.ends, h) as usize;
                    if !self.seen[n] {
                        self.seen[n] = true;
                        self.first[n] = self.entry(n, h ^ 1);
                        self.queue.push(n as u32);
                    }
                }
                if r != self.first[u] {
                    return false;
                }
            }
        }
        true
    }

    fn west(&self, v: usize) -> i32 {
        let mut w = 0;
        self.below(self.pts[v], |e| w += self.segs[e].w);
        w
    }

    fn below(&self, p: GridXY, mut f: impl FnMut(usize)) {
        let g = &self.grid;
        if self.segs.is_empty() || p.x <= g.lo.x {
            return;
        }
        let col = g.axis(p.x - 1, g.lo.x);
        for row in 0..=g.axis(p.y, g.lo.y) {
            for &e in g.items(row * g.nx + col) {
                let s = &self.segs[e as usize];
                if s.p.x < p.x
                    && p.x <= s.q.x
                    && g.axis(s.p.y.min(s.q.y), g.lo.y) == row
                    && (orient(s.p, s.q, p) > 0 || (s.q == p && s.p.y < p.y))
                {
                    f(e as usize);
                }
            }
        }
    }

    fn entry(&self, n: usize, h: u32) -> i32 {
        let left = self.left[h as usize / 2];
        let mut r = if h.is_multiple_of(2) {
            left - self.segs[h as usize / 2].w
        } else {
            left
        };
        for k in self.adj_start[n]..self.slot[h as usize] {
            r -= self.out_weight(self.adj[k as usize]);
        }
        r
    }

    fn trace(&mut self) -> bool {
        let ne = self.segs.len();
        self.fill.clear();
        self.fill.extend((0..ne).map(|e| {
            let l = self.left[e];
            match (l > 0, l - self.segs[e].w > 0) {
                (true, false) => 2 * e as u32,
                (false, true) => 2 * e as u32 + 1,
                _ => NONE,
            }
        }));
        self.used.clear();
        self.used.resize(ne, false);
        self.at.clear();
        self.at.resize(self.pts.len(), NONE);
        self.deg.clear();
        self.deg.resize(self.pts.len(), 0);
        for (e, &h) in self.fill.iter().enumerate() {
            if h != NONE {
                for v in self.ends[e] {
                    self.deg[v as usize] = self.deg[v as usize].saturating_add(1);
                }
            }
        }
        self.loops.clear();
        self.xy.clear();
        self.edge_loop.clear();
        self.edge_loop.resize(ne, NONE);
        let mut walks = 0;
        for e in 0..ne {
            let h0 = self.fill[e];
            if h0 == NONE || self.used[e] {
                continue;
            }
            self.path.clear();
            let mut h = h0;
            loop {
                self.used[h as usize / 2] = true;
                self.path.push([from(&self.ends, h), h / 2]);
                let Some(n) = self.turn(h) else {
                    return false;
                };
                if n == h0 {
                    break;
                }
                if self.used[n as usize / 2] {
                    return false;
                }
                h = n;
            }
            self.split_walk(walks);
            walks += 1;
        }
        self.walk_shell.clear();
        self.walk_shell.resize(walks as usize, NONE);
        true
    }

    fn turn(&self, h: u32) -> Option<u32> {
        let v = to(&self.ends, h) as usize;
        let (lo, hi) = (self.adj_start[v], self.adj_start[v + 1]);
        let mut k = self.slot[(h ^ 1) as usize];
        loop {
            k = if k == lo { hi - 1 } else { k - 1 };
            let g = self.adj[k as usize];
            let f = self.fill[g as usize / 2];
            if f != NONE {
                return (f == g).then_some(g);
            }
        }
    }

    fn split_walk(&mut self, walk: u32) {
        let Work {
            path,
            stack,
            at,
            pts,
            deg,
            xy,
            loops,
            edge_loop,
            ..
        } = self;
        let mut close = |vs: &[[u32; 2]], at: &mut [u32]| {
            if emit(pts, deg, vs, walk, xy, loops) {
                for &[_, e] in vs {
                    edge_loop[e as usize] = loops.len() as u32 - 1;
                }
            }
            for &[v, _] in vs {
                at[v as usize] = NONE;
            }
        };
        stack.clear();
        for &[v, e] in path.iter() {
            let s = at[v as usize];
            if s != NONE {
                close(&stack[s as usize..], at);
                stack.truncate(s as usize);
            }
            at[v as usize] = stack.len() as u32;
            stack.push([v, e]);
        }
        close(stack, at);
    }

    fn assemble(&mut self) -> bool {
        for (i, l) in self.loops.iter().enumerate() {
            if l.area > 0 {
                let s = &mut self.walk_shell[l.walk as usize];
                *s = if *s == NONE { i as u32 } else { NONE - 1 };
            }
        }
        self.holes.clear();
        for i in 0..self.loops.len() {
            let l = &self.loops[i];
            if l.area > 0 {
                continue;
            }
            let own = self.walk_shell[l.walk as usize];
            let shell = if own < NONE - 1 {
                Some(own)
            } else {
                self.holder(i)
            };
            let Some(shell) = shell else {
                return false;
            };
            self.holes.push((shell, i as u32));
        }
        self.holes.sort_unstable();
        let Work {
            loops,
            holes,
            xy,
            one,
            ..
        } = self;
        let push = |one: &mut Rings, l: &Loop| {
            let x0 = one.xy.len() as u32;
            one.xy.extend_from_slice(&xy[span(&l.xy)]);
            one.rings.push(x0..one.xy.len() as u32);
        };
        let mut k = 0;
        for (i, l) in loops.iter().enumerate() {
            if l.area <= 0 {
                continue;
            }
            let r0 = one.rings.len() as u32;
            push(one, l);
            while let Some(&(_, h)) = holes.get(k).filter(|x| x.0 as usize == i) {
                push(one, &loops[h as usize]);
                k += 1;
            }
            one.polygons.push(r0..one.rings.len() as u32);
        }
        one.features.push(0..one.polygons.len() as u32);
        true
    }

    fn holder(&mut self, hole: usize) -> Option<u32> {
        let v = *self.xy[span(&self.loops[hole].xy)].iter().min()?;
        if self.pts.binary_search(&v).is_ok_and(|id| self.deg[id] != 2) {
            return self.search(hole);
        }
        let mut hits = std::mem::take(&mut self.hits);
        hits.clear();
        self.below(v, |e| hits.push(self.edge_loop[e]));
        hits.retain(|&l| l != NONE);
        hits.sort_unstable();
        let loops = &self.loops;
        let shell = hits
            .chunk_by(|a, b| a == b)
            .filter(|run| run.len() % 2 == 1 && loops[run[0] as usize].area > 0)
            .map(|run| run[0])
            .min_by_key(|&l| (loops[l as usize].area, l));
        self.hits = hits;
        shell
    }

    fn search(&self, hole: usize) -> Option<u32> {
        let hole = &self.loops[hole];
        let inner = &self.xy[span(&hole.xy)];
        self.loops
            .iter()
            .enumerate()
            .filter(|(_, s)| {
                s.area > 0
                    && s.lo.x <= hole.lo.x
                    && s.lo.y <= hole.lo.y
                    && s.hi.x >= hole.hi.x
                    && s.hi.y >= hole.hi.y
                    && contains(&self.xy[span(&s.xy)], inner)
            })
            .min_by_key(|(i, s)| (s.area, *i))
            .map(|(i, _)| i as u32)
    }
}

fn emit(
    pts: &[GridXY],
    deg: &[u8],
    vs: &[[u32; 2]],
    walk: u32,
    xy: &mut Vec<GridXY>,
    loops: &mut Vec<Loop>,
) -> bool {
    let n = vs.len();
    let start = xy.len();
    let at = |i: usize| pts[vs[i % n][0] as usize];
    for i in 0..n {
        let (a, b, c) = (at(i + n - 1), at(i), at(i + 1));
        if deg[vs[i][0] as usize] > 2 || orient(a, b, c) != 0 {
            xy.push(b);
        }
    }
    let ring = &xy[start..];
    if ring.len() < 3 {
        xy.truncate(start);
        return false;
    }
    let area = ring
        .iter()
        .zip(ring.iter().cycle().skip(1))
        .map(|(a, b)| i128::from(a.x) * i128::from(b.y) - i128::from(b.x) * i128::from(a.y))
        .sum();
    let lo = ring.iter().fold(ring[0], |m, p| GridXY {
        x: m.x.min(p.x),
        y: m.y.min(p.y),
    });
    let hi = ring.iter().fold(ring[0], |m, p| GridXY {
        x: m.x.max(p.x),
        y: m.y.max(p.y),
    });
    loops.push(Loop {
        xy: start as u32..xy.len() as u32,
        walk,
        area,
        lo,
        hi,
    });
    true
}

fn contains(shell: &[GridXY], ring: &[GridXY]) -> bool {
    ring.iter().find_map(|&p| locate(shell, p)).unwrap_or(false)
}

fn locate(ring: &[GridXY], p: GridXY) -> Option<bool> {
    let mut inside = false;
    for (i, &a) in ring.iter().enumerate() {
        let b = ring[(i + 1) % ring.len()];
        let o = orient(a, b, p);
        if o == 0 && a.min(b) <= p && p <= a.max(b) {
            return None;
        }
        if (a.y > p.y) != (b.y > p.y) && (o > 0) == (b.y > a.y) {
            inside = !inside;
        }
    }
    Some(inside)
}

fn span(r: &Range<u32>) -> Range<usize> {
    r.start as usize..r.end as usize
}

fn seg(a: GridXY, b: GridXY, w: i32) -> Seg {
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

fn bounds(s: &Seg) -> (GridXY, GridXY) {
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

fn cancel(segs: &mut Vec<Seg>) {
    segs.sort_unstable_by_key(|s| (s.p, s.q));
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

fn split_pair(s: &Seg, t: &Seg, i: u32, j: u32, out: &mut Vec<(u32, GridXY)>) {
    let (o1, o2) = (orient(s.p, s.q, t.p), orient(s.p, s.q, t.q));
    let (o3, o4) = (orient(t.p, t.q, s.p), orient(t.p, t.q, s.q));
    let within = |a: &Seg, x: GridXY| a.p < x && x < a.q;
    if o1 == 0 && o2 == 0 {
        for (a, b, k) in [(s, t, i), (t, s, j)] {
            for x in [b.p, b.q] {
                if within(a, x) {
                    out.push((k, x));
                }
            }
        }
        return;
    }
    for (a, x, o, k) in [
        (s, t.p, o1, i),
        (s, t.q, o2, i),
        (t, s.p, o3, j),
        (t, s.q, o4, j),
    ] {
        if o == 0 && within(a, x) {
            out.push((k, x));
        }
    }
    if o1.signum() * o2.signum() < 0 && o3.signum() * o4.signum() < 0 {
        let r = crossing(s, t);
        out.push((i, r));
        out.push((j, r));
    }
}

fn crossing(s: &Seg, t: &Seg) -> GridXY {
    let (d, e) = (sub(s.q, s.p), sub(t.q, t.p));
    let (mut den, mut num) = (cross(d, e), cross(sub(t.p, s.p), e));
    if den < 0 {
        (den, num) = (-den, -num);
    }
    let at = |o: i32, v: i128| {
        let n = i128::from(o) * den + v * num;
        (2 * n + den).div_euclid(2 * den) as i32
    };
    GridXY {
        x: at(s.p.x, d.0),
        y: at(s.p.y, d.1),
    }
}

fn passes(s: &Seg, c: GridXY) -> bool {
    let dbl = |p: GridXY| (2 * i128::from(p.x), 2 * i128::from(p.y));
    let (p, q) = (dbl(s.p), dbl(s.q));
    let (x0, y0) = (2 * i128::from(c.x) - 1, 2 * i128::from(c.y) - 1);
    let (x1, y1) = (x0 + 2, y0 + 2);
    if p.0.max(q.0) < x0 || p.0.min(q.0) > x1 || p.1.max(q.1) < y0 || p.1.min(q.1) > y1 {
        return false;
    }
    let side = |x: i128, y: i128| cross((q.0 - p.0, q.1 - p.1), (x - p.0, y - p.1)).signum();
    let o = [side(x0, y0), side(x1, y0), side(x1, y1), side(x0, y1)];
    (o.contains(&1) && o.contains(&-1)) || o[0] == 0
}

fn along(s: &Seg, r: GridXY) -> i128 {
    let (d, v) = (sub(s.q, s.p), sub(r, s.p));
    d.0 * v.0 + d.1 * v.1
}

fn sub(a: GridXY, b: GridXY) -> (i128, i128) {
    (
        i128::from(a.x) - i128::from(b.x),
        i128::from(a.y) - i128::from(b.y),
    )
}

fn cross(a: (i128, i128), b: (i128, i128)) -> i128 {
    a.0 * b.1 - a.1 * b.0
}

fn orient(a: GridXY, b: GridXY, c: GridXY) -> i128 {
    cross(sub(b, a), sub(c, a))
}

fn from(ends: &[[u32; 2]], h: u32) -> u32 {
    ends[h as usize / 2][h as usize % 2]
}

fn to(ends: &[[u32; 2]], h: u32) -> u32 {
    ends[h as usize / 2][1 - h as usize % 2]
}

fn dir(pts: &[GridXY], ends: &[[u32; 2]], h: u32) -> (i128, i128) {
    sub(pts[to(ends, h) as usize], pts[from(ends, h) as usize])
}

fn angle(a: (i128, i128), b: (i128, i128)) -> Ordering {
    let half = |d: (i128, i128)| d.0 < 0 || (d.0 == 0 && d.1 < 0);
    half(a).cmp(&half(b)).then_with(|| 0.cmp(&cross(a, b)))
}

#[derive(Default)]
struct Grid {
    lo: GridXY,
    size: i64,
    nx: usize,
    start: Vec<u32>,
    fill: Vec<u32>,
    items: Vec<u32>,
}

impl Grid {
    fn build(&mut self, n: usize, bounds: impl Fn(usize) -> (GridXY, GridXY)) {
        let mut lo = GridXY {
            x: i32::MAX,
            y: i32::MAX,
        };
        let mut hi = GridXY {
            x: i32::MIN,
            y: i32::MIN,
        };
        for i in 0..n {
            let (a, b) = bounds(i);
            lo = GridXY {
                x: lo.x.min(a.x),
                y: lo.y.min(a.y),
            };
            hi = GridXY {
                x: hi.x.max(b.x),
                y: hi.y.max(b.y),
            };
        }
        let side = (i64::from(hi.x) - i64::from(lo.x)).max(i64::from(hi.y) - i64::from(lo.y)) + 1;
        self.lo = lo;
        let k = (n.isqrt() as i64 + 1).min(1024);
        self.size = (side + k - 1) / k;
        self.nx = self.axis(hi.x, lo.x) + 1;
        let cells = self.nx * (self.axis(hi.y, lo.y) + 1);
        self.start.clear();
        self.start.resize(cells + 1, 0);
        for i in 0..n {
            for c in self.cover(bounds(i)) {
                self.start[c + 1] += 1;
            }
        }
        for c in 1..self.start.len() {
            self.start[c] += self.start[c - 1];
        }
        self.fill.clear();
        self.fill.extend_from_slice(&self.start);
        self.items.clear();
        self.items.resize(self.start[cells] as usize, 0);
        for i in 0..n {
            for c in self.cover(bounds(i)) {
                self.items[self.fill[c] as usize] = i as u32;
                self.fill[c] += 1;
            }
        }
    }

    fn axis(&self, v: i32, lo: i32) -> usize {
        ((i64::from(v) - i64::from(lo)) / self.size) as usize
    }

    fn cell(&self, x: i32, y: i32) -> usize {
        self.axis(y, self.lo.y) * self.nx + self.axis(x, self.lo.x)
    }

    fn cover(&self, (a, b): (GridXY, GridXY)) -> impl Iterator<Item = usize> + use<> {
        let (x0, x1) = (self.axis(a.x, self.lo.x), self.axis(b.x, self.lo.x));
        let (y0, y1) = (self.axis(a.y, self.lo.y), self.axis(b.y, self.lo.y));
        let nx = self.nx;
        (y0..=y1).flat_map(move |y| (x0..=x1).map(move |x| y * nx + x))
    }

    fn cells(&self) -> usize {
        self.start.len() - 1
    }

    fn items(&self, cell: usize) -> &[u32] {
        &self.items[self.start[cell] as usize..self.start[cell + 1] as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    type Polygon<'a> = &'a [&'a [(i32, i32)]];

    // One group of one feature holding these polygons (first ring outer, wound as `is_valid` wants).
    fn united(polygons: &[Polygon]) -> (Rings, Counters) {
        let mut rings = Rings::default();
        let start = rings.polygons.len() as u32;
        for polygon in polygons {
            let first = rings.rings.len() as u32;
            for ring in *polygon {
                let x0 = rings.xy.len() as u32;
                rings.xy.extend(ring.iter().map(|&(x, y)| GridXY { x, y }));
                rings.rings.push(x0..rings.xy.len() as u32);
            }
            rings.polygons.push(first..rings.rings.len() as u32);
        }
        rings.features.push(start..rings.polygons.len() as u32);
        let groups = RingGroups {
            rings,
            groups: std::iter::once(0..1).collect(),
        };
        let (mut out, mut counters) = (Rings::default(), Counters::new());
        union(&groups, &mut out, &mut counters);
        (out, counters)
    }

    const A: &[(i32, i32)] = &[(0, 0), (10, 0), (10, 10), (0, 10)];

    // Twin cancellation and touch handling.
    #[test]
    fn squares_sharing_an_edge_merge_and_squares_sharing_a_corner_do_not() {
        let beside: &[(i32, i32)] = &[(10, 0), (20, 0), (20, 10), (10, 10)];
        let (out, counters) = united(&[&[A], &[beside]]);
        assert!(counters.is_empty());
        assert_eq!((out.polygons.len(), out.rings.len()), (1, 1));
        let mut ring = out.xy.clone();
        ring.sort();
        let corners = [(0, 0), (0, 10), (20, 0), (20, 10)].map(|(x, y)| GridXY { x, y });
        assert_eq!(ring, corners);

        let diagonal: &[(i32, i32)] = &[(10, 10), (20, 10), (20, 20), (10, 20)];
        let (out, counters) = united(&[&[A], &[diagonal]]);
        assert!(counters.is_empty());
        assert_eq!(out.polygons.len(), 2);
        assert!(out.rings.iter().all(|r| r.len() == 4));
    }

    // Hole binding at a touch.
    #[test]
    fn a_hole_touching_its_shell_at_one_point_is_kept() {
        let shell: &[(i32, i32)] = &[(0, 0), (30, 0), (30, 30), (0, 30)];
        let hole: &[(i32, i32)] = &[(0, 15), (10, 20), (10, 10)];
        let (out, counters) = united(&[&[shell, hole]]);
        assert!(counters.is_empty());
        assert!(is_valid(&out));
        assert_eq!((out.polygons.len(), out.rings.len()), (1, 2));
        assert_eq!(out.rings[1].len(), 3);
    }
}
