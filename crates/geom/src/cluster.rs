use std::cmp::Ordering;

use kiln_core::GridXY;

use crate::Rings;
use crate::sweep::Sweep;
use crate::union::key;
use crate::valid::{Meet, SMALL, Seg, Wide, conflict, meet, orient, ring_checks, ring_xy, seg};

// The winding step of an edge the query point lies on.
const ON: i32 = i32::MIN;

// One thread's buffers for `clusters`.
#[derive(Default)]
pub struct ClusterScratch {
    edges: Vec<Edge>,
    queries: Vec<Query>,
    sweep: Sweep,
    hits: Vec<(u32, i32)>,
    root: Vec<u32>,
}

struct Edge {
    seg: Seg,
    member: u32,
}

// A ring's first vertex; `shell` is the first ring of its polygon.
struct Query {
    p: GridXY,
    member: u32,
    ring: u32,
    shell: u32,
}

// cluster[i]: the smallest member index of member i's cluster, the members within one step of it or
// with a ring inside it, transitively; valid[i]: member i is valid and its rings nest as their roles say.
pub fn clusters(
    rings: &Rings,
    members: &[u32],
    s: &mut ClusterScratch,
    cluster: &mut Vec<u32>,
    valid: &mut Vec<bool>,
) {
    s.edges.clear();
    s.queries.clear();
    valid.clear();
    let (mut small, mut y0, mut y1) = (true, i32::MAX, i32::MIN);
    for (m, &f) in (0u32..).zip(members) {
        valid.push(ring_checks(rings, f as usize).is_some());
        for p in rings.features[f as usize].clone() {
            let polygon = rings.polygons[p as usize].clone();
            for r in polygon.clone() {
                let ring = ring_xy(rings, r);
                let Some(&first) = ring.first() else {
                    continue;
                };
                s.queries.push(Query {
                    p: first,
                    member: m,
                    ring: r,
                    shell: polygon.start,
                });
                for (i, a) in ring.iter().enumerate() {
                    small &= a.x.unsigned_abs() < SMALL && a.y.unsigned_abs() < SMALL;
                    (y0, y1) = (y0.min(a.y), y1.max(a.y));
                    s.edges.push(Edge {
                        seg: seg(ring, r, i),
                        member: m,
                    });
                }
            }
        }
    }
    s.edges.sort_unstable_by_key(|e| e.seg.min_x);
    s.queries.sort_unstable_by_key(|q| key(q.p));
    s.root.clear();
    s.root.extend(0..members.len() as u32);
    if small {
        s.sweep::<i64>(valid, y0, y1);
    } else {
        s.sweep::<i128>(valid, y0, y1);
    }
    cluster.clear();
    cluster.extend((0..members.len() as u32).map(|i| find(&mut s.root, i)));
}

impl ClusterScratch {
    // Every pair of edges whose boxes meet, and every query against the edges reaching its x.
    fn sweep<T: Wide>(&mut self, valid: &mut [bool], y0: i32, y1: i32) {
        let ClusterScratch {
            edges,
            queries,
            sweep,
            hits,
            root,
        } = self;
        sweep.reset(edges.len(), y0, y1);
        let mut queries = queries.iter().peekable();
        for (i, e) in (0u32..).zip(edges.iter()) {
            while let Some(q) = queries.next_if(|q| q.p.x <= e.seg.min_x) {
                wind::<T>(q, edges, sweep, hits, root, valid);
            }
            let lo = GridXY {
                x: e.seg.min_x,
                y: e.seg.min_y,
            };
            let hi = GridXY {
                x: e.seg.max_x,
                y: e.seg.max_y,
            };
            sweep.add(i, lo, hi, |j| {
                let t = &edges[j as usize];
                let m = e.member as usize;
                if t.member == e.member {
                    if valid[m] && conflict::<T>(&e.seg, &t.seg) {
                        valid[m] = false;
                    }
                } else if find(root, e.member) != find(root, t.member) && near::<T>(&e.seg, &t.seg)
                {
                    unite(root, e.member, t.member);
                }
            });
        }
        for q in queries {
            wind::<T>(q, edges, sweep, hits, root, valid);
        }
    }
}

// The winding of every other member at q: nonzero, or q on its boundary, joins the two; q's own
// member must read 0 at a shell and 1 at a hole, all of it from the hole's own shell.
fn wind<T: Wide>(
    q: &Query,
    edges: &[Edge],
    sweep: &mut Sweep,
    hits: &mut Vec<(u32, i32)>,
    root: &mut [u32],
    valid: &mut [bool],
) {
    hits.clear();
    let (mut own, mut shell, mut on) = (0, 0, false);
    sweep.stab(q.p.x, q.p.y, |j| {
        let e = &edges[j as usize];
        if e.seg.ring == q.ring {
            return;
        }
        let (a, b) = (e.seg.a, e.seg.b);
        let (l, r, d) = if a.x < b.x { (a, b, 1) } else { (b, a, -1) };
        let d = match orient::<T>(l, r, q.p).cmp(&T::default()) {
            Ordering::Greater => d,
            Ordering::Equal => ON,
            Ordering::Less => return,
        };
        if e.member != q.member {
            hits.push((e.member, d));
        } else if d == ON {
            on = true;
        } else {
            own += d;
            if e.seg.ring == q.shell {
                shell += d;
            }
        }
    });
    hits.sort_unstable_by_key(|h| h.0);
    for run in hits.chunk_by(|a, b| a.0 == b.0) {
        if run.iter().any(|h| h.1 == ON) || run.iter().map(|h| h.1).sum::<i32>() != 0 {
            unite(root, q.member, run[0].0);
        }
    }
    let nested = if q.ring == q.shell {
        own == 0
    } else {
        own == 1 && shell == 1
    };
    if on || !nested {
        valid[q.member as usize] = false;
    }
}

// Within one step (Chebyshev) of each other: an end of one reaches the other, or they meet.
fn near<T: Wide>(s: &Seg, t: &Seg) -> bool {
    reaches::<T>(s, t.a)
        || reaches::<T>(s, t.b)
        || reaches::<T>(t, s.a)
        || reaches::<T>(t, s.b)
        || meet::<T>(s, t) != Meet::None
}

// `s` meets the closed square c ± 1.
fn reaches<T: Wide>(s: &Seg, c: GridXY) -> bool {
    let (x0, x1) = (c.x.saturating_sub(1), c.x.saturating_add(1));
    let (y0, y1) = (c.y.saturating_sub(1), c.y.saturating_add(1));
    if s.max_x < x0 || s.min_x > x1 || s.max_y < y0 || s.min_y > y1 {
        return false;
    }
    let side = |x, y| orient::<T>(s.a, s.b, GridXY { x, y }).cmp(&T::default());
    let o = [side(x0, y0), side(x1, y0), side(x1, y1), side(x0, y1)];
    !(o.iter().all(|o| o.is_gt()) || o.iter().all(|o| o.is_lt()))
}

fn find(root: &mut [u32], mut i: u32) -> u32 {
    while root[i as usize] != i {
        let up = root[root[i as usize] as usize];
        root[i as usize] = up;
        i = up;
    }
    i
}

// The larger root joins the smaller, so a cluster's root is its smallest member.
fn unite(root: &mut [u32], a: u32, b: u32) {
    let (a, b) = (find(root, a), find(root, b));
    root[a.max(b) as usize] = a.min(b);
}
