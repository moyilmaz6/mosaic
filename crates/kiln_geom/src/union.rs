use std::ops::Range;

use kiln_core::{Counter, Counts, GridRect, GridXY};

use crate::sweep::Sweep;
use crate::valid::{SMALL, Wide, area2};
use crate::{RingGroups, Rings, ValidScratch, feature_valid};

mod grid;
mod segment;

use grid::Grid;
use segment::{
    Seg, along, angle, bounds, cancel, contains, orient, passes, seg, seg_key, snaps, split_pair,
    sub,
};

const MAX_ROUNDS: usize = 64;
const NONE: u32 = u32::MAX;
const UNSET: i32 = i32::MIN;
const OVER: i32 = 1 << 16;

// One thread's buffers for `union` and `intersect`; nothing in them outlives a call but capacity.
#[derive(Default)]
pub struct UnionScratch(Work);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Done,
    Moved,
    Empty,
    Failed,
}

impl Status {
    pub fn count(self, counts: &mut Counts) {
        match self {
            Status::Failed => counts[Counter::DroppedInvalidAfterUnion] += 1,
            Status::Empty => counts[Counter::DroppedDegenerate] += 1,
            Status::Done | Status::Moved => {}
        }
    }
}

// One output feature per group, empty unless `Done` or `Moved`; with `check`, one failing `feature_valid` is `Failed`.
pub fn union(
    groups: &RingGroups,
    check: bool,
    keep: Option<GridRect>,
    s: &mut UnionScratch,
    out: &mut Rings,
    status: &mut Vec<Status>,
) {
    out.clear();
    status.clear();
    let work = &mut s.0;
    work.keep = keep;
    work.both = false;
    for group in &groups.groups {
        work.begin();
        let small = work.gather(&groups.rings, group.clone(), 1);
        let built = work.solve_any(small);
        let start = out.polygons.len() as u32;
        let st = work.status(built, check);
        if matches!(st, Status::Done | Status::Moved) {
            append(&work.one, out);
        }
        out.features.push(start..out.polygons.len() as u32);
        status.push(st);
    }
}

// The part of the one feature of `a` inside `b`; either may overlap itself, `b` may hold signed rings; snap rounding bends no edge onto `keep`'s border.
pub fn intersect(
    a: &Rings,
    b: &Rings,
    check: bool,
    keep: Option<GridRect>,
    s: &mut UnionScratch,
    out: &mut Rings,
) -> Status {
    out.clear();
    let work = &mut s.0;
    work.keep = keep;
    work.both = true;
    work.begin();
    let small = work.gather(a, 0..a.features.len() as u32, OVER)
        & work.gather(b, 0..b.features.len() as u32, 1);
    let built = work.solve_any(small);
    let st = work.status(built, check);
    if matches!(st, Status::Done | Status::Moved) {
        append(&work.one, out);
    }
    out.features.push(0..out.polygons.len() as u32);
    st
}

fn filled(both: bool, l: i32) -> bool {
    match both {
        false => l > 0,
        true => {
            let v = l + OVER / 2;
            v.div_euclid(OVER) > 0 && v.rem_euclid(OVER) - OVER / 2 > 0
        }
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
    frags: Vec<Seg>,
    splits: Vec<(u32, GridXY)>,
    grid: Grid,
    verts: Vec<GridXY>,
    taken: Vec<bool>,
    front: Vec<GridXY>,
    near: Vec<GridXY>,
    bent: Vec<bool>,
    newly: Vec<u32>,
    pts: Vec<GridXY>,
    half: Vec<(GridXY, u32)>,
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
    valid: ValidScratch,
    moved: bool,
    qhalf: Vec<(u64, u32)>,
    sweep: Sweep,
    y0: i32,
    y1: i32,
    keep: Option<GridRect>,
    both: bool,
}

pub(crate) fn key(p: GridXY) -> u64 {
    (u64::from(p.x as u32 ^ 1 << 31) << 32) | u64::from(p.y as u32 ^ 1 << 31)
}

impl Work {
    fn begin(&mut self) {
        self.one.clear();
        self.moved = false;
        self.segs.clear();
        (self.y0, self.y1) = (i32::MAX, i32::MIN);
    }

    fn solve_any(&mut self, small: bool) -> bool {
        if small {
            self.solve::<i64>()
        } else {
            self.solve::<i128>()
        }
    }

    fn status(&mut self, built: bool, check: bool) -> Status {
        if !built {
            Status::Failed
        } else if self.one.polygons.is_empty() {
            Status::Empty
        } else if check && !feature_valid(&self.one, 0, &mut self.valid) {
            Status::Failed
        } else if self.moved {
            Status::Moved
        } else {
            Status::Done
        }
    }

    fn solve<T: Wide>(&mut self) -> bool {
        self.segs.sort_unstable_by_key(seg_key);
        cancel(&mut self.segs);
        if !self.node::<T>() {
            return false;
        }
        self.graph::<T>();
        self.windings::<T>() && self.trace::<T>() && self.assemble::<T>()
    }

    fn gather(&mut self, rings: &Rings, group: Range<u32>, w: i32) -> bool {
        let mut small = true;
        for f in group {
            for p in rings.features[f as usize].clone() {
                for r in rings.polygons[p as usize].clone() {
                    let ring = &rings.xy[span(&rings.rings[r as usize])];
                    for (i, &a) in ring.iter().enumerate() {
                        small &= a.x.unsigned_abs() < SMALL && a.y.unsigned_abs() < SMALL;
                        (self.y0, self.y1) = (self.y0.min(a.y), self.y1.max(a.y));
                        let b = ring[(i + 1) % ring.len()];
                        if a != b {
                            self.segs.push(seg(a, b, w));
                        }
                    }
                }
            }
        }
        small
    }

    fn node<T: Wide>(&mut self) -> bool {
        for round in 0..MAX_ROUNDS {
            if self.segs.is_empty() {
                return true;
            }
            let rounded = self.pairs::<T>();
            let exact = round == 0 && !rounded;
            self.moved |= rounded && round > 0;
            if rounded {
                self.index();
                self.snap::<T>();
            }
            if !self.resplit::<T>() {
                if !rounded {
                    self.index();
                }
                return true;
            }
            if exact {
                self.index();
                return true;
            }
        }
        false
    }

    fn pairs<T: Wide>(&mut self) -> bool {
        let Work {
            segs,
            splits,
            sweep,
            y0,
            y1,
            keep,
            ..
        } = self;
        splits.clear();
        sweep.reset(segs.len(), *y0, *y1);
        let mut rounded = false;
        for (i, s) in (0u32..).zip(segs.iter()) {
            let (lo, hi) = bounds(s);
            sweep.add(i, lo, hi, |j| {
                let t = &segs[j as usize];
                if s.dirty || t.dirty {
                    rounded |= split_pair::<T>(t, s, j, i, *keep, splits);
                }
            });
        }
        rounded
    }

    fn index(&mut self) {
        let segs = &self.segs;
        self.grid.build(segs.len(), |i| bounds(&segs[i]));
    }

    fn snap<T: Wide>(&mut self) {
        let Work {
            segs,
            splits,
            grid,
            verts,
            taken,
            front,
            near,
            bent,
            newly,
            keep,
            ..
        } = self;
        let keep = *keep;
        verts.clear();
        verts.extend(segs.iter().flat_map(|s| [s.p, s.q]));
        verts.sort_unstable_by_key(|&v| key(v));
        verts.dedup();
        taken.clear();
        taken.resize(verts.len(), false);
        front.clear();
        front.extend(splits.iter().map(|s| s.1));
        front.sort_unstable_by_key(|&v| key(v));
        front.dedup();
        for h in front.iter() {
            if let Ok(k) = verts.binary_search(h) {
                taken[k] = true;
            }
        }
        bent.clear();
        bent.resize(segs.len(), false);
        splits.retain(|&(e, h)| !passes::<T>(&segs[e as usize], h));
        while !front.is_empty() {
            newly.clear();
            for &h in front.iter() {
                for &e in grid.items(grid.cell(h.x, h.y)) {
                    let s = &segs[e as usize];
                    if h == s.p || h == s.q || !snaps::<T>(s, h, keep) {
                        continue;
                    }
                    splits.push((e, h));
                    if !bent[e as usize] && orient::<T>(s.p, s.q, h) != T::default() {
                        bent[e as usize] = true;
                        newly.push(e);
                    }
                }
            }
            near.clear();
            let mut heat = |v: GridXY| {
                if let Ok(k) = verts.binary_search(&v)
                    && !taken[k]
                {
                    taken[k] = true;
                    near.push(v);
                }
            };
            for &e in newly.iter() {
                let s = &segs[e as usize];
                heat(s.p);
                heat(s.q);
                for c in grid.cover(bounds(s)) {
                    for &t in grid.items(c) {
                        let t = &segs[t as usize];
                        for v in [t.p, t.q] {
                            if v != s.p && v != s.q && snaps::<T>(s, v, keep) {
                                heat(v);
                            }
                        }
                    }
                }
            }
            std::mem::swap(front, near);
        }
    }

    fn resplit<T: Wide>(&mut self) -> bool {
        let segs = &self.segs;
        self.splits.sort_unstable_by(|a, b| {
            let s = &segs[a.0 as usize];
            a.0.cmp(&b.0)
                .then_with(|| along::<T>(s, a.1).cmp(&along::<T>(s, b.1)))
                .then(a.1.cmp(&b.1))
        });
        self.next.clear();
        self.frags.clear();
        let mut k = 0;
        for (i, s) in segs.iter().enumerate() {
            let at = self.frags.len();
            let mut a = s.p;
            while let Some(&(_, r)) = self.splits.get(k).filter(|x| x.0 as usize == i) {
                k += 1;
                if r != a && r != s.q {
                    self.frags.push(seg(a, r, s.w));
                    a = r;
                }
            }
            if self.frags.len() > at {
                self.frags.push(seg(a, s.q, s.w));
            } else {
                self.next.push(Seg { dirty: false, ..*s });
            }
        }
        if self.frags.is_empty() {
            std::mem::swap(&mut self.segs, &mut self.next);
            return false;
        }
        self.frags.sort_unstable_by_key(seg_key);
        let (clean, frags, segs) = (&self.next, &self.frags, &mut self.segs);
        segs.clear();
        let (mut i, mut j) = (0, 0);
        while i < clean.len() && j < frags.len() {
            if seg_key(&frags[j]) < seg_key(&clean[i]) {
                segs.push(frags[j]);
                j += 1;
            } else {
                segs.push(clean[i]);
                i += 1;
            }
        }
        segs.extend_from_slice(&clean[i..]);
        segs.extend_from_slice(&frags[j..]);
        cancel(segs);
        true
    }

    fn graph<T: Wide>(&mut self) {
        let Work {
            segs,
            half,
            pts,
            ends,
            adj,
            adj_start,
            slot,
            qhalf,
            ..
        } = self;
        qhalf.clear();
        qhalf.extend(
            (0u32..)
                .zip(segs.iter())
                .map(|(e, s)| (key(s.q), 2 * e + 1)),
        );
        qhalf.sort_unstable();
        half.clear();
        let mut q = qhalf.iter().peekable();
        for (e, s) in (0u32..).zip(segs.iter()) {
            while let Some(&(_, h)) = q.next_if(|&&qh| qh < (key(s.p), 2 * e)) {
                half.push((segs[h as usize / 2].q, h));
            }
            half.push((s.p, 2 * e));
        }
        half.extend(q.map(|&(_, h)| (segs[h as usize / 2].q, h)));
        pts.clear();
        adj.clear();
        adj_start.clear();
        ends.clear();
        ends.resize(segs.len(), [0; 2]);
        for &(p, h) in half.iter() {
            if pts.last() != Some(&p) {
                adj_start.push(adj.len() as u32);
                pts.push(p);
            }
            ends[h as usize / 2][h as usize % 2] = pts.len() as u32 - 1;
            adj.push(h);
        }
        adj_start.push(adj.len() as u32);
        let dir = |h: u32| {
            let s = &segs[h as usize / 2];
            if h.is_multiple_of(2) {
                sub::<T>(s.q, s.p)
            } else {
                sub::<T>(s.p, s.q)
            }
        };
        for w in adj_start.windows(2) {
            let run = &mut adj[w[0] as usize..w[1] as usize];
            if run.len() > 1 {
                run.sort_unstable_by(|&a, &b| angle::<T>(dir(a), dir(b)));
            }
        }
        slot.clear();
        slot.resize(adj.len(), 0);
        for (k, &h) in (0u32..).zip(adj.iter()) {
            slot[h as usize] = k;
        }
    }

    fn out_weight(&self, h: u32) -> i32 {
        let w = self.segs[h as usize / 2].w;
        if h.is_multiple_of(2) { w } else { -w }
    }

    fn windings<T: Wide>(&mut self) -> bool {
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
            self.first[v] = self.west::<T>(v);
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

    fn west<T: Wide>(&self, v: usize) -> i32 {
        let mut w = 0;
        self.below::<T>(self.pts[v], |e| w += self.segs[e].w);
        w
    }

    fn below<T: Wide>(&self, p: GridXY, mut f: impl FnMut(usize)) {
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
                    && (orient::<T>(s.p, s.q, p) > T::default() || (s.q == p && s.p.y < p.y))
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

    fn trace<T: Wide>(&mut self) -> bool {
        let ne = self.segs.len();
        let both = self.both;
        self.fill.clear();
        self.fill.extend((0..ne).map(|e| {
            let l = self.left[e];
            match (filled(both, l), filled(both, l - self.segs[e].w)) {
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
            self.split_walk::<T>(walks);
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

    fn split_walk<T: Wide>(&mut self, walk: u32) {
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
            if emit::<T>(pts, deg, vs, walk, xy, loops) {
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

    fn assemble<T: Wide>(&mut self) -> bool {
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
                self.holder::<T>(i)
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

    fn holder<T: Wide>(&mut self, hole: usize) -> Option<u32> {
        let v = *self.xy[span(&self.loops[hole].xy)].iter().min()?;
        if self.pts.binary_search(&v).is_ok_and(|id| self.deg[id] != 2) {
            return self.search::<T>(hole);
        }
        let mut hits = std::mem::take(&mut self.hits);
        hits.clear();
        self.below::<T>(v, |e| hits.push(self.edge_loop[e]));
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

    fn search<T: Wide>(&self, hole: usize) -> Option<u32> {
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
                    && contains::<T>(&self.xy[span(&s.xy)], inner)
            })
            .min_by_key(|(i, s)| (s.area, *i))
            .map(|(i, _)| i as u32)
    }
}

fn emit<T: Wide>(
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
        if deg[vs[i][0] as usize] > 2 || orient::<T>(a, b, c) != T::default() {
            xy.push(b);
        }
    }
    let ring = &xy[start..];
    if ring.len() < 3 {
        xy.truncate(start);
        return false;
    }
    let area = area2(ring);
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

fn span(r: &Range<u32>) -> Range<usize> {
    r.start as usize..r.end as usize
}

fn from(ends: &[[u32; 2]], h: u32) -> u32 {
    ends[h as usize / 2][h as usize % 2]
}

fn to(ends: &[[u32; 2]], h: u32) -> u32 {
    ends[h as usize / 2][1 - h as usize % 2]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::is_valid;

    type Polygon<'a> = &'a [&'a [(i32, i32)]];

    fn united(polygons: &[Polygon]) -> (Rings, Counts) {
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
        let (mut out, mut status, mut counts) = (Rings::default(), Vec::new(), Counts::default());
        union(
            &groups,
            true,
            None,
            &mut UnionScratch::default(),
            &mut out,
            &mut status,
        );
        status.iter().for_each(|s| s.count(&mut counts));
        (out, counts)
    }

    const A: &[(i32, i32)] = &[(0, 0), (10, 0), (10, 10), (0, 10)];

    #[test]
    fn squares_sharing_an_edge_merge_and_squares_sharing_a_corner_do_not() {
        let beside: &[(i32, i32)] = &[(10, 0), (20, 0), (20, 10), (10, 10)];
        let (out, counts) = united(&[&[A], &[beside]]);
        assert_eq!(counts, Counts::default());
        assert_eq!((out.polygons.len(), out.rings.len()), (1, 1));
        let mut ring = out.xy.clone();
        ring.sort();
        let corners = [(0, 0), (0, 10), (20, 0), (20, 10)].map(|(x, y)| GridXY { x, y });
        assert_eq!(ring, corners);

        let diagonal: &[(i32, i32)] = &[(10, 10), (20, 10), (20, 20), (10, 20)];
        let (out, counts) = united(&[&[A], &[diagonal]]);
        assert_eq!(counts, Counts::default());
        assert_eq!(out.polygons.len(), 2);
        assert!(out.rings.iter().all(|r| r.len() == 4));
    }

    #[test]
    fn a_hole_touching_its_shell_at_one_point_is_kept() {
        let shell: &[(i32, i32)] = &[(0, 0), (30, 0), (30, 30), (0, 30)];
        let hole: &[(i32, i32)] = &[(0, 15), (10, 20), (10, 10)];
        let (out, counts) = united(&[&[shell, hole]]);
        assert_eq!(counts, Counts::default());
        assert!(is_valid(&out));
        assert_eq!((out.polygons.len(), out.rings.len()), (1, 2));
        assert_eq!(out.rings[1].len(), 3);
    }
}
