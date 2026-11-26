use std::ops::Range;

use kiln_core::{Counter, Counts, GridXY};

use crate::sweep::Sweep;
use crate::valid::area2;
use crate::{RingGroups, Rings, Status, UnionScratch, ValidScratch, feature_valid, union};

// How far, in tile units, an arc's chords may cut inside its circle.
const ARC_TOL: f64 = 0.5;
const NONE: u32 = u32::MAX;

// Gap closing in tile units: half the gap, twice the smallest area kept, and the largest box side that may be dropped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gap {
    pub half: i32,
    pub min_area2: i64,
    pub whole: i32,
}

// One thread's buffers for `close_gaps`; nothing in them outlives a call but capacity.
#[derive(Default)]
pub struct GapScratch {
    valid: ValidScratch,
    ok: Vec<bool>,
    repair: RingGroups,
    repaired: Rings,
    status: Vec<Status>,
    // The members left after repair, one feature each, in member order.
    members: Rings,
    boxes: Vec<[i32; 4]>,
    by_x: Vec<u32>,
    root: Vec<u32>,
    sweep: Sweep,
    order: Vec<u32>,
    clusters: Vec<Cluster>,
    grown: RingGroups,
    dilated: Rings,
    shrunk: RingGroups,
    closed: Rings,
    // Per grown group: its feature in `closed`, or NONE when its closing failed.
    at: Vec<u32>,
    retry: RingGroups,
    retried: Rings,
}

struct Cluster {
    // Indexes `order`.
    members: Range<u32>,
    how: How,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum How {
    // One convex ring, its own closing.
    Through,
    Closed(u32),
    // The plain union of the members, after the closing failed.
    Retried(u32),
    Dropped,
}

// Appends the closing by `gap.half` of the members' union as one feature's polygons, parts and holes under
// `gap.min_area2` dropped where their box fits `gap.whole`; returns their range.
pub fn close_gaps(
    rings: &mut Rings,
    members: &[u32],
    gap: Gap,
    check: bool,
    s: &mut GapScratch,
    us: &mut UnionScratch,
    counts: &mut Counts,
) -> Range<u32> {
    s.normalize(rings, members, check, us, counts);
    s.cluster(gap.half);
    s.close(gap.half, check, us, counts);
    s.emit(rings, gap, counts)
}

impl GapScratch {
    // Members that fail `feature_valid` replaced by their union, dropped when it leaves nothing.
    fn normalize(
        &mut self,
        rings: &Rings,
        members: &[u32],
        check: bool,
        us: &mut UnionScratch,
        counts: &mut Counts,
    ) {
        self.ok.clear();
        self.ok.extend(
            members
                .iter()
                .map(|&f| feature_valid(rings, f as usize, &mut self.valid)),
        );
        self.repair.clear();
        for (&f, _) in members.iter().zip(&self.ok).filter(|(_, ok)| !**ok) {
            let at = self.repair.rings.features.len() as u32;
            let polygons = copy(rings, f as usize, &mut self.repair.rings);
            self.repair.rings.features.push(polygons);
            self.repair.groups.push(at..at + 1);
        }
        if !self.repair.groups.is_empty() {
            unite(
                &self.repair,
                check,
                us,
                &mut self.repaired,
                &mut self.status,
                counts,
            );
        }
        self.members.clear();
        let mut repaired = 0;
        for (&f, &ok) in members.iter().zip(&self.ok) {
            let (src, f) = if ok {
                (rings, f as usize)
            } else {
                self.status[repaired].count(counts);
                repaired += 1;
                (&self.repaired, repaired - 1)
            };
            if !src.features[f].is_empty() {
                let polygons = copy(src, f, &mut self.members);
                self.members.features.push(polygons);
            }
        }
    }

    // Members whose boxes grown by `half` meet, transitively, as clusters in order of their first member.
    fn cluster(&mut self, half: i32) {
        let m = &self.members;
        let n = m.features.len();
        self.boxes.clear();
        self.boxes.extend((0..n).map(|f| {
            let b = outer_box(m, f);
            [b[0] - half, b[1] - half, b[2] + half, b[3] + half]
        }));
        let boxes = &self.boxes;
        self.by_x.clear();
        self.by_x.extend(0..n as u32);
        self.by_x
            .sort_unstable_by_key(|&i| (boxes[i as usize][0], i));
        let (y0, y1) = boxes.iter().fold((i32::MAX, i32::MIN), |(lo, hi), b| {
            (lo.min(b[1]), hi.max(b[3]))
        });
        self.sweep.reset(n, y0, y1);
        let root = &mut self.root;
        root.clear();
        root.extend(0..n as u32);
        for &i in &self.by_x {
            let [x0, y0, x1, y1] = boxes[i as usize];
            let (lo, hi) = (GridXY { x: x0, y: y0 }, GridXY { x: x1, y: y1 });
            self.sweep.add(i, lo, hi, |j| {
                let (a, b) = (find(root, i), find(root, j));
                root[a.max(b) as usize] = a.min(b);
            });
        }
        for i in 0..n as u32 {
            root[i as usize] = find(root, i);
        }
        self.order.clear();
        self.order.extend(0..n as u32);
        self.order.sort_unstable_by_key(|&i| (root[i as usize], i));
        self.clusters.clear();
        let mut start = 0;
        for run in self
            .order
            .chunk_by(|&a, &b| root[a as usize] == root[b as usize])
        {
            let end = start + run.len() as u32;
            let how = match run {
                [f] if convex(m, *f as usize) => How::Through,
                _ => How::Dropped,
            };
            self.clusters.push(Cluster {
                members: start..end,
                how,
            });
            start = end;
        }
    }

    // Every cluster but the convex ones dilated, then eroded, in one batched union each; a failed closing falls back
    // to the plain union of the cluster's members.
    fn close(&mut self, half: i32, check: bool, us: &mut UnionScratch, counts: &mut Counts) {
        self.grown.clear();
        for c in self.clusters.iter().filter(|c| c.how != How::Through) {
            let at = self.grown.rings.features.len() as u32;
            for &f in &self.order[span(&c.members)] {
                offset_feature(&self.members, f as usize, half, &mut self.grown.rings);
            }
            self.grown
                .groups
                .push(at..self.grown.rings.features.len() as u32);
        }
        if self.grown.groups.is_empty() {
            return;
        }
        unite(
            &self.grown,
            check,
            us,
            &mut self.dilated,
            &mut self.status,
            counts,
        );
        self.at.clear();
        self.at.extend(
            self.status
                .iter()
                .map(|&st| if fails(st) { NONE } else { 0 }),
        );
        if half > 0 {
            self.shrunk.clear();
            for (g, _) in self.at.iter().enumerate().filter(|(_, at)| **at != NONE) {
                let at = self.shrunk.rings.features.len() as u32;
                offset_feature(&self.dilated, g, -half, &mut self.shrunk.rings);
                self.shrunk.groups.push(at..at + 1);
            }
            unite(
                &self.shrunk,
                check,
                us,
                &mut self.closed,
                &mut self.status,
                counts,
            );
            for (k, at) in (0u32..).zip(self.at.iter_mut().filter(|at| **at != NONE)) {
                *at = if fails(self.status[k as usize]) {
                    NONE
                } else {
                    k
                };
            }
        } else {
            std::mem::swap(&mut self.closed, &mut self.dilated);
            for (g, at) in (0u32..).zip(self.at.iter_mut()) {
                if *at != NONE {
                    *at = g;
                }
            }
        }
        self.retry.clear();
        let grown = self.clusters.iter_mut().filter(|c| c.how != How::Through);
        for (c, &at) in grown.zip(&self.at) {
            if at != NONE {
                c.how = How::Closed(at);
                continue;
            }
            c.how = How::Retried(self.retry.groups.len() as u32);
            let r0 = self.retry.rings.features.len() as u32;
            for &f in &self.order[span(&c.members)] {
                let polygons = copy(&self.members, f as usize, &mut self.retry.rings);
                self.retry.rings.features.push(polygons);
            }
            self.retry
                .groups
                .push(r0..self.retry.rings.features.len() as u32);
        }
        if self.retry.groups.is_empty() {
            return;
        }
        counts[Counter::UnionFallbacks] += self.retry.groups.len() as u64;
        unite(
            &self.retry,
            check,
            us,
            &mut self.retried,
            &mut self.status,
            counts,
        );
        for c in &mut self.clusters {
            if let How::Retried(g) = c.how {
                let st = self.status[g as usize];
                st.count(counts);
                if fails(st) {
                    c.how = How::Dropped;
                }
            }
        }
    }

    // Every cluster's result appended to `rings` as polygons, small parts dropped and small holes filled.
    fn emit(&self, rings: &mut Rings, gap: Gap, counts: &mut Counts) -> Range<u32> {
        let p0 = rings.polygons.len() as u32;
        for c in &self.clusters {
            let (src, f) = match c.how {
                How::Through => (&self.members, self.order[c.members.start as usize]),
                How::Closed(g) => (&self.closed, g),
                How::Retried(g) => (&self.retried, g),
                How::Dropped => continue,
            };
            let small = |r: u32| {
                let ring = &src.xy[span(&src.rings[r as usize])];
                let [x0, y0, x1, y1] = ring_box(ring);
                (x1 - x0).max(y1 - y0) <= gap.whole && area2(ring).abs() < i128::from(gap.min_area2)
            };
            for p in src.features[f as usize].clone() {
                let polygon = src.polygons[p as usize].clone();
                if small(polygon.start) {
                    continue;
                }
                if c.how == How::Through {
                    counts[Counter::MergePassThrough] += 1;
                }
                let r0 = rings.rings.len() as u32;
                for r in polygon.clone() {
                    if r == polygon.start || !small(r) {
                        let x0 = rings.xy.len() as u32;
                        rings
                            .xy
                            .extend_from_slice(&src.xy[span(&src.rings[r as usize])]);
                        rings.rings.push(x0..rings.xy.len() as u32);
                    }
                }
                rings.polygons.push(r0..rings.rings.len() as u32);
            }
        }
        p0..rings.polygons.len() as u32
    }
}

fn unite(
    groups: &RingGroups,
    check: bool,
    us: &mut UnionScratch,
    out: &mut Rings,
    status: &mut Vec<Status>,
    counts: &mut Counts,
) {
    union(groups, check, us, out, status);
    counts[Counter::UnionCalls] += groups.groups.len() as u64;
    counts[Counter::UnionVertices] += groups.rings.xy.len() as u64;
}

fn fails(st: Status) -> bool {
    matches!(st, Status::Failed | Status::Empty)
}

fn find(root: &mut [u32], mut i: u32) -> u32 {
    while root[i as usize] != i {
        root[i as usize] = root[root[i as usize] as usize];
        i = root[i as usize];
    }
    i
}

fn span(r: &Range<u32>) -> Range<usize> {
    r.start as usize..r.end as usize
}

// Appends feature `f`'s polygons, rings and vertices to `dst`; returns its new polygon range.
fn copy(src: &Rings, f: usize, dst: &mut Rings) -> Range<u32> {
    let p0 = dst.polygons.len() as u32;
    for p in src.features[f].clone() {
        let r0 = dst.rings.len() as u32;
        for r in src.polygons[p as usize].clone() {
            let x0 = dst.xy.len() as u32;
            dst.xy
                .extend_from_slice(&src.xy[span(&src.rings[r as usize])]);
            dst.rings.push(x0..dst.xy.len() as u32);
        }
        dst.polygons.push(r0..dst.rings.len() as u32);
    }
    p0..dst.polygons.len() as u32
}

fn ring_box(ring: &[GridXY]) -> [i32; 4] {
    ring.iter()
        .fold([i32::MAX, i32::MAX, i32::MIN, i32::MIN], |b, q| {
            [b[0].min(q.x), b[1].min(q.y), b[2].max(q.x), b[3].max(q.y)]
        })
}

// The box of feature `f`'s outer rings.
fn outer_box(m: &Rings, f: usize) -> [i32; 4] {
    m.features[f]
        .clone()
        .map(|p| ring_box(&m.xy[span(&m.rings[m.polygons[p as usize].start as usize])]))
        .fold([i32::MAX, i32::MAX, i32::MIN, i32::MIN], |a, b| {
            [
                a[0].min(b[0]),
                a[1].min(b[1]),
                a[2].max(b[2]),
                a[3].max(b[3]),
            ]
        })
}

fn turn(a: GridXY, v: GridXY, b: GridXY) -> (i64, i64) {
    let (ex, ey) = (i64::from(v.x - a.x), i64::from(v.y - a.y));
    let (fx, fy) = (i64::from(b.x - v.x), i64::from(b.y - v.y));
    (ex * fy - ey * fx, ex * fx + ey * fy)
}

// Feature `f` one polygon of one ring that never turns right.
fn convex(m: &Rings, f: usize) -> bool {
    let ps = &m.features[f];
    let polygon = &m.polygons[ps.start as usize];
    if ps.len() != 1 || polygon.len() != 1 {
        return false;
    }
    let ring = &m.xy[span(&m.rings[polygon.start as usize])];
    let n = ring.len();
    (0..n).all(|i| turn(ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]).0 >= 0)
}

// Each ring of feature `f` offset by `d` as its own polygon, one feature in `dst`.
fn offset_feature(src: &Rings, f: usize, d: i32, dst: &mut Rings) {
    let p0 = dst.polygons.len() as u32;
    for p in src.features[f].clone() {
        for r in src.polygons[p as usize].clone() {
            let x0 = dst.xy.len() as u32;
            offset(&src.xy[span(&src.rings[r as usize])], d, &mut dst.xy);
            let r0 = dst.rings.len() as u32;
            dst.rings.push(x0..dst.xy.len() as u32);
            dst.polygons.push(r0..r0 + 1);
        }
    }
    dst.features.push(p0..dst.polygons.len() as u32);
}

// The raw offset of a ring by `d` along its right normals (outward for an outer ring): an arc around each corner the
// offset opens, a path back through the vertex at each corner it folds; a positive-winding union cleans it up.
fn offset(ring: &[GridXY], d: i32, out: &mut Vec<GridXY>) {
    if d == 0 {
        out.extend_from_slice(ring);
        return;
    }
    let r = f64::from(d);
    let dir = f64::from(d.signum());
    let cos = 1.0 - ARC_TOL / r.abs();
    let sin = (1.0 - cos * cos).sqrt();
    let normal = |a: GridXY, b: GridXY| {
        let (dx, dy) = (f64::from(b.x - a.x), f64::from(b.y - a.y));
        let len = (dx * dx + dy * dy).sqrt();
        [dy / len, -dx / len]
    };
    let at = |v: GridXY, n: [f64; 2]| GridXY {
        x: v.x + (r * n[0]).round_ties_even() as i32,
        y: v.y + (r * n[1]).round_ties_even() as i32,
    };
    let n = ring.len();
    for i in 0..n {
        let (a, v, b) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
        if a == v || v == b {
            continue;
        }
        let (n_in, n_out) = (normal(a, v), normal(v, b));
        let (cross, dot) = turn(a, v, b);
        out.push(at(v, n_in));
        if cross == 0 && dot > 0 {
            continue;
        }
        let opens = cross.signum() == i64::from(d.signum()) || cross == 0;
        if !opens {
            out.push(v);
        } else {
            let mut u = n_in;
            loop {
                u = [u[0] * cos - dir * u[1] * sin, dir * u[0] * sin + u[1] * cos];
                let ahead = (u[0] * n_out[1] - u[1] * n_out[0]) * dir;
                if ahead < 0.0 || (ahead == 0.0 && u[0] * n_out[0] + u[1] * n_out[1] > 0.0) {
                    break;
                }
                out.push(at(v, u));
            }
        }
        out.push(at(v, n_out));
    }
}
