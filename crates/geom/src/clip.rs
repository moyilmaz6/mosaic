use std::cmp::Ordering;
use std::ops::Range;

use kiln_core::{GridRect, GridXY};

use crate::valid::{area2, cross, turn_order, vector};
use crate::{Chain, Chains, Lines, Rings};

// One thread's buffers for `clip_close`; nothing in them outlives a call but capacity.
#[derive(Default)]
pub struct ClipScratch {
    kept: Scratch,
    stored: Scratch,
    chains: Chains,
    open: Vec<Chain>,
}

// Appends one feature: `kept` clipped to `rect` and closed along it by ring direction. When no kept
// ring decides the square's side, `stored` fills every stored chain of the feature and returns where
// they are complete, or None when it has shown they cannot hold the square, and `held` stands for an
// interior record or a hidden hole in the tile. Returns true when the stored geometry was gathered.
// Kept chains end on `complete`. A closing is kept only when it has the exact winding of the kept rings at
// the boundary; otherwise every ring is clipped keeping its winding and left to repair.
pub fn clip_close(
    kept: &Chains,
    rect: GridRect,
    complete: GridRect,
    held: bool,
    stored: impl FnOnce(&mut Chains) -> Option<GridRect>,
    s: &mut ClipScratch,
    out: &mut Rings,
) -> bool {
    close_in(kept, Square::new(rect), complete, held, stored, s, out)
}

// `clip_close` to one cell of `tile`: a crossing strictly inside the tile is never rounded onto its edge.
pub(crate) fn clip_cell(
    kept: &Chains,
    cell: GridRect,
    tile: GridRect,
    stored: impl FnOnce(&mut Chains) -> Option<GridRect>,
    s: &mut ClipScratch,
    out: &mut Rings,
) {
    let mut sq = Square::new(cell);
    sq.keep = Some(Bounds {
        x0: tile.min_x.into(),
        y0: tile.min_y.into(),
        x1: tile.max_x.into(),
        y1: tile.max_y.into(),
    });
    close_in(kept, sq, tile, false, stored, s, out);
}

fn close_in(
    kept: &Chains,
    sq: Square,
    complete: GridRect,
    held: bool,
    stored: impl FnOnce(&mut Chains) -> Option<GridRect>,
    s: &mut ClipScratch,
    out: &mut Rings,
) -> bool {
    let ClipScratch {
        kept: k,
        stored: st,
        chains,
        open,
    } = s;
    k.region(&kept.xy, &kept.chains, &sq);
    if k.frags.is_empty() && k.cands.is_empty() {
        chains.clear();
        let mut slow = false;
        let inside = stored(chains).is_some_and(|complete| {
            slow = true;
            st.square_inside(chains, complete, held, &sq)
        });
        if inside {
            k.square(&sq);
        }
        k.emit(out);
        return slow;
    }
    let beyond = close_open(kept, complete, open, st);
    let fast = if k.frags.is_empty() {
        Some((sq.probe((sq.x1 - sq.x0) >> 1), None))
    } else if k.order(&sq) {
        k.gap(&sq).map(|(p, exit)| (p, Some(i64::from(exit))))
    } else {
        None
    };
    let agreed = fast.and_then(|(p, c)| {
        let w = winding(kept, st, beyond, p.0, p.1)?;
        match c {
            Some(c) => (w == c).then_some(None),
            None => (w == 0 || w == 1).then_some(Some(w == 1)),
        }
    });
    match agreed {
        None => wound(kept, &sq, beyond, st, out),
        Some(None) => {
            k.link(&sq);
            k.emit(out);
        }
        Some(Some(inside)) => {
            if inside {
                k.square(&sq);
            }
            k.emit(out);
        }
    }
    false
}

// Closes the open kept chains along `complete` into `st`'s rings; true when only closed rings were kept
// and the widest of them is a hole, so what lies beyond them holds the read cells.
fn close_open(kept: &Chains, complete: GridRect, open: &mut Vec<Chain>, st: &mut Scratch) -> bool {
    open.clear();
    let mut widest = (0i128, false);
    for c in &kept.chains {
        if !c.closed {
            open.push(c.clone());
            continue;
        }
        let xy = &kept.xy[c.xy.start as usize..c.xy.end as usize];
        if xy.len() >= 3 {
            let a = area2(xy);
            if a.abs() > widest.0 {
                widest = (a.abs(), a < 0);
            }
        }
    }
    let q = Square::new(complete);
    st.region(&kept.xy, open, &q);
    if !st.frags.is_empty() {
        st.close(&q);
    }
    open.is_empty() && widest.1
}

// The winding at doubled point `p` of the closed kept rings, the closed open chains in `st` and what lies
// beyond them, counted along the ray out through the boundary along `n`; None when `p` is on a ring.
fn winding(kept: &Chains, st: &Scratch, beyond: bool, p: [i64; 2], n: [i64; 2]) -> Option<i64> {
    let mut w = i64::from(beyond);
    for c in kept.chains.iter().filter(|c| c.closed) {
        w += ray(&kept.xy[c.xy.start as usize..c.xy.end as usize], p, n)?;
    }
    for c in &st.cands {
        w += ray(st.ring(c), p, n)?;
    }
    Some(w)
}

// Signed crossings of the closed ring with the ray from doubled `p` along the axis unit `n`.
fn ray(ring: &[GridXY], p: [i64; 2], n: [i64; 2]) -> Option<i64> {
    let along = |x: i64, y: i64| (x * n[0] + y * n[1], y * n[0] - x * n[1]);
    let (pu, pv) = along(p[0], p[1]);
    let m = ring.len();
    let mut w = 0;
    for i in 0..m {
        let (a, b) = (ring[i], ring[(i + 1) % m]);
        let a = along(2 * i64::from(a.x), 2 * i64::from(a.y));
        let b = along(2 * i64::from(b.x), 2 * i64::from(b.y));
        let (up, down) = (a.1 < pv && pv < b.1, b.1 < pv && pv < a.1);
        if !(up || down) {
            continue;
        }
        let o = i128::from(b.0 - a.0) * i128::from(pv - a.1)
            - i128::from(b.1 - a.1) * i128::from(pu - a.0);
        match o.cmp(&0) {
            Ordering::Equal => return None,
            Ordering::Greater if up => w += 1,
            Ordering::Less if down => w -= 1,
            _ => {}
        }
    }
    Some(w)
}

// Clips one line to the half-open `rect` (a stretch along a max edge is outside), with the same crossing
// rule. Appends its pieces as lines of one feature.
pub fn clip_lines(xy: &[GridXY], rect: GridRect, out: &mut Lines) {
    let sq = Square::new(rect);
    let first_line = out.lines.len() as u32;
    let mut open = None;
    for w in xy.windows(2) {
        let (a, b) = (w[0], w[1]);
        let Some(c) = sq.line(a, b) else {
            end_line(out, open.take());
            continue;
        };
        if open.is_none() {
            open = Some(out.xy.len());
            out.xy.push(sq.start(a, b, c));
        }
        push_new(&mut out.xy, sq.end(a, b, c));
        if c.leave.is_some() {
            end_line(out, open.take());
        }
    }
    end_line(out, open);
    out.features.push(first_line..out.lines.len() as u32);
}

fn end_line(out: &mut Lines, open: Option<usize>) {
    if let Some(start) = open {
        if out.xy.len() - start >= 2 {
            out.lines.push(start as u32..out.xy.len() as u32);
        } else {
            out.xy.truncate(start);
        }
    }
}

fn push_new(xy: &mut Vec<GridXY>, p: GridXY) {
    if xy.last() != Some(&p) {
        xy.push(p);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

// The part of a segment inside the closed square, of positive length; `None` ends are the segment's own.
#[derive(Clone, Copy)]
struct Chord {
    enter: Option<Side>,
    leave: Option<Side>,
}

#[derive(Clone, Copy)]
struct Square {
    rect: GridRect,
    x0: i64,
    y0: i64,
    x1: i64,
    y1: i64,
    keep: Option<Bounds>,
}

#[derive(Clone, Copy)]
struct Bounds {
    x0: i64,
    y0: i64,
    x1: i64,
    y1: i64,
}

impl Square {
    fn new(rect: GridRect) -> Square {
        Square {
            rect,
            x0: rect.min_x.into(),
            y0: rect.min_y.into(),
            x1: rect.max_x.into(),
            y1: rect.max_y.into(),
            keep: None,
        }
    }

    fn chord(&self, a: GridXY, b: GridXY) -> Option<Chord> {
        self.span(a, b).map(|s| s.0)
    }

    // The chord and its parameters along a to b, entering and leaving.
    fn span(&self, a: GridXY, b: GridXY) -> Option<(Chord, Ratio, Ratio)> {
        if a == b {
            return None;
        }
        let r = &self.rect;
        let inner = |p: GridXY| r.min_x < p.x && p.x < r.max_x && r.min_y < p.y && p.y < r.max_y;
        if inner(a) && inner(b) {
            let c = Chord {
                enter: None,
                leave: None,
            };
            return Some((c, (0, 1), (1, 1)));
        }
        if (a.x < r.min_x && b.x < r.min_x)
            || (a.x > r.max_x && b.x > r.max_x)
            || (a.y < r.min_y && b.y < r.min_y)
            || (a.y > r.max_y && b.y > r.max_y)
        {
            return None;
        }
        let ([dx, dy], ax, ay) = (vector(a, b), i64::from(a.x), i64::from(a.y));
        let (mut t0, mut t1) = ((0, 1), (1, 1));
        let mut c = Chord {
            enter: None,
            leave: None,
        };
        for (p, q, side) in [
            (-dx, ax - self.x0, Side::Left),
            (dx, self.x1 - ax, Side::Right),
            (-dy, ay - self.y0, Side::Top),
            (dy, self.y1 - ay, Side::Bottom),
        ] {
            match p.cmp(&0) {
                Ordering::Equal if q < 0 => return None,
                Ordering::Equal => {}
                Ordering::Less => {
                    if less(t0, (-q, -p)) {
                        t0 = (-q, -p);
                        c.enter = Some(side);
                    }
                }
                Ordering::Greater => {
                    if less((q, p), t1) {
                        t1 = (q, p);
                        c.leave = Some(side);
                    }
                }
            }
        }
        less(t0, t1).then_some((c, t0, t1))
    }

    // The boundary point at position `pos`.
    fn at(&self, pos: i64) -> GridXY {
        let (w, h) = (self.x1 - self.x0, self.y1 - self.y0);
        let pos = pos.rem_euclid(self.perimeter());
        let (x, y) = if pos < w {
            (self.x0 + pos, self.y0)
        } else if pos < w + h {
            (self.x1, self.y0 + pos - w)
        } else if pos < 2 * w + h {
            (self.x1 - (pos - w - h), self.y1)
        } else {
            (self.x0, self.y1 - (pos - 2 * w - h))
        };
        GridXY {
            x: x as i32,
            y: y as i32,
        }
    }

    // Half a step in from the boundary point at `pos` and half a step on clockwise, in doubled coordinates,
    // with the outward normal there; `pos` is off the corners.
    fn probe(&self, pos: i64) -> Probe {
        let pos = pos.rem_euclid(self.perimeter());
        let n = self.outward(pos);
        let b = doubled(self.at(pos));
        ([b[0] - n[0] - n[1], b[1] - n[1] + n[0]], n)
    }

    fn clamp(&self, p: GridXY) -> GridXY {
        let r = &self.rect;
        GridXY {
            x: p.x.clamp(r.min_x, r.max_x),
            y: p.y.clamp(r.min_y, r.max_y),
        }
    }

    // Appends the corners a to b passes over, for its parameters in lo..=hi, in order along it.
    fn corners_passed(
        &self,
        a: GridXY,
        b: GridXY,
        lo: (i64, i64),
        hi: (i64, i64),
        xy: &mut Vec<GridXY>,
    ) {
        let ([dx, dy], ax, ay) = (vector(a, b), i64::from(a.x), i64::from(a.y));
        let (left, right) = ((dx, self.x0 - ax), (-dx, ax - self.x1));
        let (top, bottom) = ((dy, self.y0 - ay), (-dy, ay - self.y1));
        let mut hits: [Option<((i64, i64), GridXY)>; 4] = [None; 4];
        for (k, (cx, cy)) in [(left, top), (right, top), (right, bottom), (left, bottom)]
            .into_iter()
            .enumerate()
        {
            let (mut t0, mut t1) = (lo, hi);
            let mut empty = false;
            for (p, q) in [cx, cy] {
                match p.cmp(&0) {
                    Ordering::Equal => empty |= q < 0,
                    Ordering::Greater if less((q, p), t1) => t1 = (q, p),
                    Ordering::Less if less(t0, (-q, -p)) => t0 = (-q, -p),
                    _ => {}
                }
            }
            if !empty && !less(t1, t0) {
                hits[k] = Some((t0, self.corners()[k].1));
            }
        }
        let mut hits: Vec<_> = hits.into_iter().flatten().collect();
        hits.sort_by(|a, b| less(b.0, a.0).cmp(&less(a.0, b.0)));
        for (_, c) in hits {
            push_new(xy, c);
        }
    }

    // The ring clipped by moving what lies outside onto the boundary: every inside point keeps its winding.
    fn clamp_ring(&self, ring: &[GridXY], out: &mut Rings) {
        let (n, start) = (ring.len(), out.xy.len());
        if n < 3 {
            return;
        }
        let xy = &mut out.xy;
        push_new(xy, self.clamp(ring[0]));
        for i in 0..n {
            let (a, b) = (ring[i], ring[(i + 1) % n]);
            let Some((c, t0, t1)) = self.span(a, b) else {
                self.corners_passed(a, b, (0, 1), (1, 1), xy);
                push_new(xy, self.clamp(b));
                continue;
            };
            if c.enter.is_some() {
                self.corners_passed(a, b, (0, 1), t0, xy);
                push_new(xy, self.start(a, b, c));
            }
            push_new(xy, self.end(a, b, c));
            if c.leave.is_some() {
                self.corners_passed(a, b, t1, (1, 1), xy);
                push_new(xy, self.clamp(b));
            }
        }
        while xy.len() > start + 1 && xy[start] == xy[xy.len() - 1] {
            xy.pop();
        }
        if xy.len() - start < 3 {
            xy.truncate(start);
            return;
        }
        let r = out.rings.len() as u32;
        out.rings.push(start as u32..xy.len() as u32);
        out.polygons.push(r..r + 1);
    }

    // A polygon edge counts only where it runs through the open square.
    fn inside(&self, a: GridXY, b: GridXY) -> Option<Chord> {
        let x = i64::from(a.x);
        let y = i64::from(a.y);
        let along = (a.x == b.x && (x == self.x0 || x == self.x1))
            || (a.y == b.y && (y == self.y0 || y == self.y1));
        self.chord(a, b).filter(|_| !along)
    }

    // A line segment counts where it runs through the half-open square: along a min edge it is in,
    // along a max edge out.
    fn line(&self, a: GridXY, b: GridXY) -> Option<Chord> {
        let along_max =
            (a.x == b.x && i64::from(a.x) == self.x1) || (a.y == b.y && i64::from(a.y) == self.y1);
        self.chord(a, b).filter(|_| !along_max)
    }

    // How far past the rounded crossing the exact one lies, clockwise along the boundary: (num, den), den > 0.
    fn past(&self, a: GridXY, b: GridXY, side: Option<Side>) -> (i64, i64) {
        let Some(side) = side else {
            return (0, 1);
        };
        let (p, q) = if a <= b { (a, b) } else { (b, a) };
        let c = self.cut(p, q, side);
        let sign = match side {
            Side::Left | Side::Bottom => -1,
            Side::Right | Side::Top => 1,
        };
        let r = self.free(&c) - c.base;
        let small = |v: i64| v.unsigned_abs() < SMALL;
        // At most |d| / 2, or 3 |d| / 2 where `keep` moved the crossing.
        let off = if small(c.n) && small(c.m) && small(c.d) {
            c.n * c.m - r * c.d
        } else {
            (i128::from(c.n) * i128::from(c.m) - i128::from(r) * i128::from(c.d)) as i64
        };
        (sign * c.d.signum() * off, c.d.abs())
    }

    fn cut(&self, p: GridXY, q: GridXY, side: Side) -> Cut {
        let [dx, dy] = vector(p, q);
        let (px, py) = (i64::from(p.x), i64::from(p.y));
        match side {
            Side::Left | Side::Right => {
                let x = if side == Side::Left { self.x0 } else { self.x1 };
                Cut {
                    fixed: x,
                    base: py,
                    n: dy,
                    m: x - px,
                    d: dx,
                    along_x: false,
                }
            }
            Side::Top | Side::Bottom => {
                let y = if side == Side::Top { self.y0 } else { self.y1 };
                Cut {
                    fixed: y,
                    base: px,
                    n: dx,
                    m: y - py,
                    d: dy,
                    along_x: true,
                }
            }
        }
    }

    fn free(&self, c: &Cut) -> i64 {
        let r = c.base + round_div(c.n, c.m, c.d);
        let Some(k) = self.keep else {
            return r;
        };
        let (lo, hi) = if c.along_x {
            (k.x0, k.x1)
        } else {
            (k.y0, k.y1)
        };
        let side_of = |v: i64| {
            let d = i128::from(c.d);
            let e = i128::from(c.n) * i128::from(c.m) - i128::from(v - c.base) * d;
            e.signum() * d.signum()
        };
        if r <= lo && side_of(lo) > 0 {
            lo + 1
        } else if r >= hi && side_of(hi) < 0 {
            hi - 1
        } else {
            r
        }
    }

    fn start(&self, a: GridXY, b: GridXY, c: Chord) -> GridXY {
        c.enter.map_or(a, |side| self.crossing(a, b, side))
    }

    fn end(&self, a: GridXY, b: GridXY, c: Chord) -> GridXY {
        c.leave.map_or(b, |side| self.crossing(a, b, side))
    }

    // From the end points in canonical order, so a segment and its twin give the same point.
    fn crossing(&self, a: GridXY, b: GridXY, side: Side) -> GridXY {
        let (p, q) = if a <= b { (a, b) } else { (b, a) };
        let c = self.cut(p, q, side);
        let (fixed, free) = (c.fixed as i32, self.free(&c) as i32);
        if c.along_x {
            GridXY { x: free, y: fixed }
        } else {
            GridXY { x: fixed, y: free }
        }
    }

    fn perimeter(&self) -> i64 {
        2 * (self.x1 - self.x0 + self.y1 - self.y0)
    }

    // Position along the boundary, clockwise (y down) from the top-left corner.
    fn pos(&self, p: GridXY) -> Option<i64> {
        let (x, y) = (i64::from(p.x), i64::from(p.y));
        let (w, h) = (self.x1 - self.x0, self.y1 - self.y0);
        if x < self.x0 || x > self.x1 || y < self.y0 || y > self.y1 {
            None
        } else if y == self.y0 {
            Some(x - self.x0)
        } else if x == self.x1 {
            Some(w + y - self.y0)
        } else if y == self.y1 {
            Some(w + h + self.x1 - x)
        } else if x == self.x0 {
            Some(2 * w + h + self.y1 - y)
        } else {
            None
        }
    }

    fn corners(&self) -> [(i64, GridXY); 4] {
        let r = self.rect;
        let (w, h) = (self.x1 - self.x0, self.y1 - self.y0);
        [
            (
                0,
                GridXY {
                    x: r.min_x,
                    y: r.min_y,
                },
            ),
            (
                w,
                GridXY {
                    x: r.max_x,
                    y: r.min_y,
                },
            ),
            (
                w + h,
                GridXY {
                    x: r.max_x,
                    y: r.max_y,
                },
            ),
            (
                2 * w + h,
                GridXY {
                    x: r.min_x,
                    y: r.max_y,
                },
            ),
        ]
    }

    // Points away from the square at a boundary position: the edge normal, or the diagonal at a corner.
    fn outward(&self, pos: i64) -> [i64; 2] {
        let (w, h) = (self.x1 - self.x0, self.y1 - self.y0);
        match pos {
            0 => [-1, -1],
            p if p == w => [1, -1],
            p if p == w + h => [1, 1],
            p if p == 2 * w + h => [-1, 1],
            p if p < w => [0, -1],
            p if p < w + h => [1, 0],
            p if p < 2 * w + h => [0, 1],
            _ => [-1, 0],
        }
    }

    // Appends the corners passed going clockwise from `from` to `to`; `lap` when they meet after a full turn.
    fn walk(&self, from: i64, to: i64, lap: bool, xy: &mut Vec<GridXY>) {
        let l = self.perimeter();
        let mut d = (to - from).rem_euclid(l);
        if d == 0 && lap {
            d = l;
        }
        let mut cs = self.corners().map(|(c, p)| ((c - from).rem_euclid(l), p));
        cs.sort_unstable_by_key(|c| c.0);
        for (off, p) in cs {
            if off > 0 && off < d {
                push_new(xy, p);
            }
        }
    }
}

const SMALL: u64 = 1 << 30;

type Probe = ([i64; 2], [i64; 2]);

type Ratio = (i64, i64);

#[derive(Clone, Copy)]
struct Cut {
    fixed: i64,
    base: i64,
    n: i64,
    m: i64,
    d: i64,
    along_x: bool,
}

fn less(a: (i64, i64), b: (i64, i64)) -> bool {
    let small = |v: i64| v.unsigned_abs() < SMALL;
    if small(a.0) && small(a.1) && small(b.0) && small(b.1) {
        return a.0 * b.1 < b.0 * a.1;
    }
    i128::from(a.0) * i128::from(b.1) < i128::from(b.0) * i128::from(a.1)
}

// n * m / d to the nearest integer, ties up.
fn round_div(n: i64, m: i64, d: i64) -> i64 {
    let small = |v: i64| v.unsigned_abs() < SMALL;
    if small(n) && small(m) && small(d) {
        let (p, d) = if d < 0 { (-(n * m), -d) } else { (n * m, d) };
        return (2 * p + d).div_euclid(2 * d);
    }
    let (p, d) = (i128::from(n) * i128::from(m), i128::from(d));
    let (p, d) = if d < 0 { (-p, -d) } else { (p, d) };
    (2 * p + d).div_euclid(2 * d) as i64
}

// Inside, outside, or `None` on the boundary; `p` is in doubled coordinates.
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

fn doubled(p: GridXY) -> [i64; 2] {
    [2 * i64::from(p.x), 2 * i64::from(p.y)]
}

// A fragment's end on the boundary: its direction into the square and `Square::past` of its crossing.
#[derive(Clone, Copy)]
struct End {
    dir: [i64; 2],
    past: (i64, i64),
}

struct Frag {
    pts: Range<u32>,
    exit_at: u32,
}

#[derive(Clone, Copy)]
struct Event {
    pos: i64,
    // The exact crossing's offset from `pos` (`Square::past`): crossings rounded together keep their order.
    past: (i64, i64),
    dir: [i64; 2],
    frag: u32,
    exit: bool,
}

struct Cand {
    xy: Range<u32>,
    area: i128,
    min: GridXY,
    max: GridXY,
}

#[derive(Default)]
struct Scratch {
    pts: Vec<GridXY>,
    frags: Vec<Frag>,
    events: Vec<Event>,
    next: Vec<u32>,
    used: Vec<bool>,
    ring_xy: Vec<GridXY>,
    cands: Vec<Cand>,
    order: Vec<u32>,
    outers: Vec<u32>,
    holes: Vec<(u32, u32)>,
}

impl Scratch {
    // The runs of `chains` through the square as fragments, and the rings wholly inside it as candidates.
    fn region(&mut self, xy: &[GridXY], chains: &[Chain], sq: &Square) {
        self.pts.clear();
        self.frags.clear();
        self.events.clear();
        self.ring_xy.clear();
        self.cands.clear();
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
                    for &p in xy {
                        push_new(&mut self.ring_xy, p);
                    }
                    seal(&mut self.ring_xy, &mut self.cands, start);
                }
                None => {}
            }
        }
    }

    // Walks `count` segments from segment `first`, appending each run through the square as a fragment.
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
        let frag = self.frags.len() as u32;
        self.events.push(Event {
            pos: entry_pos,
            past: entry.past,
            dir: entry.dir,
            frag,
            exit: false,
        });
        self.events.push(Event {
            pos: exit_pos,
            past: exit.past,
            dir: exit.dir,
            frag,
            exit: true,
        });
        self.frags.push(Frag {
            pts: start as u32..self.pts.len() as u32,
            exit_at: 0,
        });
    }

    fn close(&mut self, sq: &Square) {
        self.order(sq);
        self.link(sq);
    }

    // Sorts the crossings along the boundary; false when exits and entries do not alternate, as no set of simple rings can.
    fn order(&mut self, sq: &Square) -> bool {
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
            if e.exit {
                frags[e.frag as usize].exit_at = k as u32;
            }
        }
        let n = events.len();
        (0..n).all(|k| events[k].exit != events[(k + 1) % n].exit)
    }

    // A probe in the widest gap between sorted crossings, far enough from both, and whether the crossing
    // before it is an exit.
    fn gap(&self, sq: &Square) -> Option<(Probe, bool)> {
        let (n, l) = (self.events.len(), sq.perimeter());
        let (k, width) = (0..n)
            .map(|k| {
                (
                    k,
                    (self.events[(k + 1) % n].pos - self.events[k].pos).rem_euclid(l),
                )
            })
            .map(|(k, d)| (k, if d == 0 && k == n - 1 { l } else { d }))
            .max_by_key(|&(k, d)| (d, std::cmp::Reverse(k)))?;
        if width < 8 {
            return None;
        }
        let mut pos = self.events[k].pos + width / 2;
        if sq.corners().iter().any(|c| c.0 == pos.rem_euclid(l)) {
            pos += 1;
        }
        Some((sq.probe(pos), self.events[k].exit))
    }

    fn square(&mut self, sq: &Square) {
        let start = self.ring_xy.len();
        self.ring_xy.extend(sq.corners().map(|c| c.1));
        seal(&mut self.ring_xy, &mut self.cands, start);
    }

    // Links each exit to the next entry clockwise along the boundary and walks the rings.
    fn link(&mut self, sq: &Square) {
        let Self {
            pts,
            frags,
            events,
            next,
            used,
            ring_xy,
            cands,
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
                for &p in &pts[r.start as usize..r.end as usize] {
                    push_new(ring_xy, p);
                }
                let x = frags[f].exit_at as usize;
                let en = next[x] as usize;
                sq.walk(events[x].pos, events[en].pos, en < x, ring_xy);
                f = events[en].frag as usize;
            }
            seal(ring_xy, cands, start);
        }
    }

    // With no kept ring deciding, whether the square is inside the stored geometry at its centre.
    fn square_inside(
        &mut self,
        stored: &Chains,
        complete: GridRect,
        held: bool,
        sq: &Square,
    ) -> bool {
        // Odd doubled coordinates: never on a grid line.
        let probe = [(sq.x0 + sq.x1) | 1, (sq.y0 + sq.y1) | 1];
        let q = Square::new(complete);
        self.region(&stored.xy, &stored.chains, &q);
        let background = if self.frags.is_empty() {
            self.outermost().map_or(held, |c| c.area < 0)
        } else {
            self.close(&q);
            false
        };
        let winding: i64 = self
            .cands
            .iter()
            .filter(|c| locate(self.ring(c), probe) == Some(true))
            .map(|c| c.area.signum() as i64)
            .sum();
        i64::from(background) + winding > 0
    }

    // The ring with the smallest first vertex, the largest on a tie: no other candidate holds it.
    fn outermost(&self) -> Option<&Cand> {
        self.cands.iter().min_by(|a, b| {
            a.min_first(&self.ring_xy)
                .cmp(&b.min_first(&self.ring_xy))
                .then(b.area.abs().cmp(&a.area.abs()))
        })
    }

    fn ring(&self, c: &Cand) -> &[GridXY] {
        &self.ring_xy[c.xy.start as usize..c.xy.end as usize]
    }

    // Outer rings in order of their first vertex, each followed by the holes it holds.
    fn emit(&mut self, out: &mut Rings) {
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
            let owner = if outers.len() == 1 {
                Some(0)
            } else {
                outers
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
                    .map(|(k, _)| k)
            };
            if let Some(k) = owner {
                holes.push((k as u32, h));
            }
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
    }
}

impl Cand {
    fn min_first(&self, xy: &[GridXY]) -> GridXY {
        xy[self.xy.start as usize]
    }
}

// Closes the ring at `start..`; keeps it, starting at its smallest vertex, unless it has no area.
fn seal(xy: &mut Vec<GridXY>, cands: &mut Vec<Cand>, start: usize) {
    while xy.len() > start + 1 && xy[start] == xy[xy.len() - 1] {
        xy.pop();
    }
    let ring = &mut xy[start..];
    let area = if ring.len() >= 3 { area2(ring) } else { 0 };
    if area == 0 {
        xy.truncate(start);
        return;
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
}

// Every closed kept ring and every closed open chain in `st` clipped by `Square::clamp_ring`, one polygon
// each, with the square itself when what lies beyond holds it.
fn wound(kept: &Chains, sq: &Square, beyond: bool, st: &Scratch, out: &mut Rings) {
    let first = out.polygons.len() as u32;
    for c in kept.chains.iter().filter(|c| c.closed) {
        sq.clamp_ring(&kept.xy[c.xy.start as usize..c.xy.end as usize], out);
    }
    for c in &st.cands {
        sq.clamp_ring(st.ring(c), out);
    }
    if beyond {
        sq.clamp_ring(&sq.corners().map(|c| c.1), out);
    }
    out.features.push(first..out.polygons.len() as u32);
}

// A segment that runs into the square from outside it; `None` when the ring is wholly in or out.
fn first_entry(xy: &[GridXY], sq: &Square) -> Option<usize> {
    let n = xy.len();
    let mut prev = sq.inside(xy[n - 1], xy[0]).is_some();
    for i in 0..n {
        let cur = sq.inside(xy[i], xy[(i + 1) % n]);
        if cur.is_some_and(|c| c.enter.is_some() || !prev) {
            return Some(i);
        }
        prev = cur.is_some();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(x: i32, y: i32) -> GridXY {
        GridXY { x, y }
    }

    fn filled(input: &Chains, complete: GridRect, rect: GridRect) -> bool {
        let mut out = Rings::default();
        let stored = |s: &mut Chains| {
            s.clone_from(input);
            Some(complete)
        };
        clip_close(
            input,
            rect,
            complete,
            false,
            stored,
            &mut ClipScratch::default(),
            &mut out,
        );
        match out.polygons.len() {
            0 => false,
            1 => {
                assert_eq!(out.rings.len(), 1);
                assert_eq!(out.xy.len(), 4, "the square itself");
                true
            }
            n => panic!("{n} polygons"),
        }
    }

    // This rule failed twice on real data.
    #[test]
    fn a_square_nothing_crosses_follows_the_stored_winding() {
        let outer = [at(0, 0), at(100, 0), at(100, 100), at(0, 100)];
        let hole = [at(30, 30), at(30, 70), at(70, 70), at(70, 30)];
        let input = Chains {
            xy: [outer, hole].concat(),
            chains: vec![
                Chain {
                    xy: 0..4,
                    closed: true,
                },
                Chain {
                    xy: 4..8,
                    closed: true,
                },
            ],
        };
        let complete = GridRect {
            min_x: -50,
            min_y: -50,
            max_x: 150,
            max_y: 150,
        };
        let square = |lo, hi| GridRect {
            min_x: lo,
            min_y: lo,
            max_x: hi,
            max_y: hi,
        };
        assert!(
            filled(&input, complete, square(5, 15)),
            "inside the polygon"
        );
        assert!(!filled(&input, complete, square(40, 50)), "inside its hole");
    }
}
