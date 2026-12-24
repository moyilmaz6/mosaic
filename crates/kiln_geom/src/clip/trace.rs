use std::ops::Range;

use kiln_core::GridXY;

use super::square::{Square, doubled, less};
use super::{extend_ring, first_entry, push_new};
use crate::valid::{area2, cross, flat, turn_order, vector};
use crate::{Chain, Rings};

fn locate(ring: &[GridXY], p: [i64; 2]) -> Option<bool> {
    let n = ring.len();
    let mut inside = false;
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        let [ax, ay] = [2 * i64::from(a.x), 2 * i64::from(a.y)];
        let [bx, by] = [2 * i64::from(b.x), 2 * i64::from(b.y)];
        let o = cross([bx - ax, by - ay], [p[0] - ax, p[1] - ay]);
        if o == 0
            && ax.min(bx) <= p[0]
            && p[0] <= ax.max(bx)
            && ay.min(by) <= p[1]
            && p[1] <= ay.max(by)
        {
            return None;
        }
        if (ay > p[1]) != (by > p[1]) && (o > 0) == (by > ay) {
            inside = !inside;
        }
    }
    Some(inside)
}

#[derive(Clone, Copy)]
struct End {
    dir: [i64; 2],
    past: (i64, i64),
}

pub(super) struct Frag {
    pts: Range<u32>,
    entry_at: u32,
    exit_at: u32,
}

#[derive(Clone, Copy)]
struct Event {
    pos: i64,
    past: (i64, i64),
    dir: [i64; 2],
    frag: u32,
    exit: bool,
}

pub(super) struct Cand {
    xy: Range<u32>,
    area: i128,
    min: GridXY,
    max: GridXY,
}

#[derive(Default)]
pub(super) struct Scratch {
    pts: Vec<GridXY>,
    pub(super) frags: Vec<Frag>,
    events: Vec<Event>,
    next: Vec<u32>,
    used: Vec<bool>,
    ring_xy: Vec<GridXY>,
    pub(super) cands: Vec<Cand>,
    order: Vec<u32>,
    outers: Vec<u32>,
    holes: Vec<(u32, u32)>,
    pub(super) turned: bool,
}

impl Scratch {
    pub(super) fn region(&mut self, xy: &[GridXY], chains: &[Chain], sq: &Square) {
        self.pts.clear();
        self.frags.clear();
        self.events.clear();
        self.ring_xy.clear();
        self.cands.clear();
        self.turned = false;
        for chain in chains {
            let xy = &xy[chain.xy.start as usize..chain.xy.end as usize];
            let n = xy.len();
            if !chain.closed {
                if n >= 2 {
                    self.trace(xy, 0, n - 1, sq);
                }
                continue;
            }
            if n < 3 {
                continue;
            }
            match first_entry(xy, sq) {
                Some(start) => self.trace(xy, start, n, sq),
                None if sq.inside(xy[n - 1], xy[0]).is_some() => {
                    let start = self.ring_xy.len();
                    extend_ring(&mut self.ring_xy, start, xy);
                    self.turned |= seal(&mut self.ring_xy, &mut self.cands, start) == Some(0);
                }
                None => {}
            }
        }
    }

    fn trace(&mut self, xy: &[GridXY], first: usize, count: usize, sq: &Square) {
        let n = xy.len();
        let mut open: Option<(usize, End)> = None;
        let mut last = End {
            dir: [0, 0],
            past: (0, 1),
        };
        for k in 0..count {
            let i = (first + k) % n;
            let (a, b) = (xy[i], xy[(i + 1) % n]);
            let Some(c) = sq.inside(a, b) else {
                self.finish(open.take(), last, sq);
                continue;
            };
            if open.is_none() {
                let entry = End {
                    dir: vector(a, b),
                    past: sq.past(a, b, c.enter),
                };
                open = Some((self.pts.len(), entry));
                self.pts.push(sq.start(a, b, c));
            }
            push_new(&mut self.pts, sq.end(a, b, c));
            last = End {
                dir: vector(b, a),
                past: sq.past(a, b, c.leave),
            };
            if c.leave.is_some() {
                self.finish(open.take(), last, sq);
            }
        }
        self.finish(open, last, sq);
    }

    fn finish(&mut self, open: Option<(usize, End)>, exit: End, sq: &Square) {
        let Some((start, entry)) = open else {
            return;
        };
        let (first, last) = (self.pts[start], self.pts[self.pts.len() - 1]);
        let (Some(entry_pos), Some(exit_pos)) = (sq.pos(first), sq.pos(last)) else {
            self.pts.truncate(start);
            return;
        };
        let walk = |pos: i64, past: (i64, i64)| {
            if pos == 0 && past.0 <= 0 {
                sq.perimeter()
            } else {
                pos
            }
        };
        let frag = self.frags.len() as u32;
        self.events.push(Event {
            pos: walk(entry_pos, entry.past),
            past: entry.past,
            dir: entry.dir,
            frag,
            exit: false,
        });
        self.events.push(Event {
            pos: walk(exit_pos, exit.past),
            past: exit.past,
            dir: exit.dir,
            frag,
            exit: true,
        });
        self.frags.push(Frag {
            pts: start as u32..self.pts.len() as u32,
            entry_at: 0,
            exit_at: 0,
        });
    }

    pub(super) fn order(&mut self, sq: &Square) {
        let Self {
            pts, frags, events, ..
        } = self;
        let frag_pts = |f: u32| {
            let r = &frags[f as usize].pts;
            &pts[r.start as usize..r.end as usize]
        };
        events.sort_by(|a, b| {
            a.pos
                .cmp(&b.pos)
                .then_with(|| less(b.past, a.past).cmp(&less(a.past, b.past)))
                .then_with(|| turn_order(sq.outward(a.pos), b.dir, a.dir))
                .then(a.exit.cmp(&b.exit))
                .then_with(|| frag_pts(a.frag).cmp(frag_pts(b.frag)))
                .then(a.frag.cmp(&b.frag))
        });
        for (k, e) in events.iter().enumerate() {
            let f = &mut frags[e.frag as usize];
            if e.exit {
                f.exit_at = k as u32;
            } else {
                f.entry_at = k as u32;
            }
        }
    }

    pub(super) fn counted(&self, w: i32) -> bool {
        let mut c = w;
        (0..=1).contains(&c)
            && self.events.iter().all(|e| {
                c += if e.exit { 1 } else { -1 };
                (0..=1).contains(&c)
            })
    }

    pub(super) fn closures(&mut self, sq: &Square, w: i32) {
        let Self {
            pts,
            frags,
            events,
            ring_xy,
            cands,
            ..
        } = self;
        let mut over = 0;
        for f in frags.iter() {
            let (x, en) = (f.exit_at as usize, f.entry_at as usize);
            over += i32::from(en < x);
            let start = ring_xy.len();
            extend_ring(
                ring_xy,
                start,
                &pts[f.pts.start as usize..f.pts.end as usize],
            );
            sq.walk(events[x].pos, events[en].pos, en < x, ring_xy);
            seal(ring_xy, cands, start);
        }
        let c = w - over;
        for _ in 0..c.unsigned_abs() {
            let start = ring_xy.len();
            ring_xy.extend(sq.corners().map(|c| c.1));
            if c < 0 {
                ring_xy[start..].reverse();
            }
            seal(ring_xy, cands, start);
        }
    }

    pub(super) fn square(&mut self, sq: &Square) {
        let start = self.ring_xy.len();
        self.ring_xy.extend(sq.corners().map(|c| c.1));
        seal(&mut self.ring_xy, &mut self.cands, start);
    }

    pub(super) fn link(&mut self, sq: &Square) {
        let Self {
            pts,
            frags,
            events,
            next,
            used,
            ring_xy,
            cands,
            turned,
            ..
        } = self;
        next.clear();
        next.resize(events.len(), 0);
        let mut after = events.iter().position(|e| !e.exit).unwrap_or(0) as u32;
        for k in (0..events.len()).rev() {
            next[k] = after;
            if !events[k].exit {
                after = k as u32;
            }
        }
        used.clear();
        used.resize(frags.len(), false);
        for e in events.iter() {
            if e.exit || used[e.frag as usize] {
                continue;
            }
            let start = ring_xy.len();
            let mut f = e.frag as usize;
            while !used[f] {
                used[f] = true;
                let r = frags[f].pts.clone();
                extend_ring(ring_xy, start, &pts[r.start as usize..r.end as usize]);
                let x = frags[f].exit_at as usize;
                let en = next[x] as usize;
                sq.walk(events[x].pos, events[en].pos, en < x, ring_xy);
                f = events[en].frag as usize;
            }
            *turned |= seal(ring_xy, cands, start).is_some_and(|a| a <= 0);
        }
    }

    pub(super) fn emit(&mut self, out: &mut Rings) -> bool {
        let Self {
            ring_xy,
            cands,
            order,
            outers,
            holes,
            ..
        } = self;
        let ring = |c: &Cand| &ring_xy[c.xy.start as usize..c.xy.end as usize];
        order.clear();
        order.extend(0..cands.len() as u32);
        order.sort_by(|&a, &b| {
            let (a, b) = (&cands[a as usize], &cands[b as usize]);
            ring(a).cmp(ring(b)).then(a.area.cmp(&b.area))
        });
        outers.clear();
        outers.extend(
            order
                .iter()
                .copied()
                .filter(|&c| cands[c as usize].area > 0),
        );
        holes.clear();
        for &h in order.iter().filter(|&&c| cands[c as usize].area < 0) {
            let hole = &cands[h as usize];
            let owner = outers
                .iter()
                .enumerate()
                .filter(|&(_, &o)| {
                    let o = &cands[o as usize];
                    o.min.x <= hole.min.x
                        && o.min.y <= hole.min.y
                        && hole.max.x <= o.max.x
                        && hole.max.y <= o.max.y
                        && ring(hole)
                            .iter()
                            .find_map(|&p| locate(ring(o), doubled(p)))
                            .unwrap_or(true)
                })
                .min_by_key(|&(_, &o)| cands[o as usize].area)
                .map(|(k, _)| k);
            let Some(k) = owner else {
                return false;
            };
            holes.push((k as u32, h));
        }
        holes.sort_by_key(|h| h.0);
        let first_polygon = out.polygons.len() as u32;
        let mut hole = holes.iter().peekable();
        for (k, &o) in outers.iter().enumerate() {
            let first_ring = out.rings.len() as u32;
            let polygon = std::iter::once(o).chain(std::iter::from_fn(|| {
                hole.next_if(|h| h.0 == k as u32).map(|h| h.1)
            }));
            for c in polygon {
                let start = out.xy.len() as u32;
                out.xy.extend_from_slice(ring(&cands[c as usize]));
                out.rings.push(start..out.xy.len() as u32);
            }
            out.polygons.push(first_ring..out.rings.len() as u32);
        }
        out.features.push(first_polygon..out.polygons.len() as u32);
        true
    }

    pub(super) fn emit_signed(&mut self, out: &mut Rings) {
        let Self {
            ring_xy,
            cands,
            order,
            ..
        } = self;
        let ring = |c: &Cand| &ring_xy[c.xy.start as usize..c.xy.end as usize];
        order.clear();
        order.extend(0..cands.len() as u32);
        order.sort_by(|&a, &b| {
            let (a, b) = (&cands[a as usize], &cands[b as usize]);
            ring(a).cmp(ring(b)).then(a.area.cmp(&b.area))
        });
        let first_polygon = out.polygons.len() as u32;
        for &c in order.iter() {
            let start = out.xy.len() as u32;
            out.xy.extend_from_slice(ring(&cands[c as usize]));
            let r = out.rings.len() as u32;
            out.rings.push(start..out.xy.len() as u32);
            out.polygons.push(r..r + 1);
        }
        out.features.push(first_polygon..out.polygons.len() as u32);
    }
}

fn seal(xy: &mut Vec<GridXY>, cands: &mut Vec<Cand>, start: usize) -> Option<i128> {
    while xy.len() > start + 1 && xy[start] == xy[xy.len() - 1] {
        xy.pop();
    }
    let ring = &mut xy[start..];
    let area = if ring.len() >= 3 { area2(ring) } else { 0 };
    if area == 0 && flat(ring) {
        xy.truncate(start);
        return None;
    }
    let first = (0..ring.len()).min_by_key(|&i| ring[i]).unwrap_or(0);
    ring.rotate_left(first);
    let (min, max) = ring.iter().fold((ring[0], ring[0]), |(lo, hi), p| {
        (
            GridXY {
                x: lo.x.min(p.x),
                y: lo.y.min(p.y),
            },
            GridXY {
                x: hi.x.max(p.x),
                y: hi.y.max(p.y),
            },
        )
    });
    cands.push(Cand {
        xy: start as u32..xy.len() as u32,
        area,
        min,
        max,
    });
    Some(area)
}
