use std::cmp::Ordering;
use std::ops::Range;

use kiln_core::{GridRect, GridXY};

use crate::valid::{area2, cross, flat, turn_order, vector};
use crate::{Chain, Chains, Lines, Rings};

// One thread's buffers for `clip_close`; nothing in them outlives a call but capacity.
#[derive(Default)]
pub struct ClipScratch {
    kept: Scratch,
}

// Appends the region of winding above zero inside `rect`, `w` the winding just inside its north-west corner; true when only `union` resolves it.
pub fn clip_close(
    kept: &Chains,
    rect: GridRect,
    w: i32,
    s: &mut ClipScratch,
    out: &mut Rings,
) -> bool {
    close_in(kept, Square::new(rect), w, s, out)
}

pub(crate) fn clip_cell(
    kept: &Chains,
    cell: GridRect,
    tile: GridRect,
    w: i32,
    s: &mut ClipScratch,
    out: &mut Rings,
) -> bool {
    let mut sq = Square::new(cell);
    sq.keep = Some(Bounds::of(tile));
    close_in(kept, sq, w, s, out)
}

fn close_in(kept: &Chains, sq: Square, w: i32, s: &mut ClipScratch, out: &mut Rings) -> bool {
    let k = &mut s.kept;
    k.region(&kept.xy, &kept.chains, &sq);
    k.order(&sq);
    if k.counted(w) {
        if k.frags.is_empty() {
            if w == 1 {
                k.square(&sq);
            }
        } else {
            k.link(&sq);
        }
        if !k.turned && k.emit(out) {
            return false;
        }
        k.emit_signed(out);
        return true;
    }
    if k.frags.is_empty() && k.cands.is_empty() {
        if w > 0 {
            k.square(&sq);
        }
        k.emit(out);
        return false;
    }
    k.closures(&sq, w);
    k.emit_signed(out);
    true
}

// The closed square of one tile: the same crossings as `clip_close`, never rounded onto another of its edges.
#[derive(Clone, Copy)]
pub struct TileSquare(Square);

// The part of a segment inside a `TileSquare`; `enters` and `leaves` when an end is a crossing.
#[derive(Clone, Copy, Debug)]
pub struct Span {
    pub start: GridXY,
    pub end: GridXY,
    pub enters: bool,
    pub leaves: bool,
}

impl TileSquare {
    pub fn new(rect: GridRect) -> TileSquare {
        let mut sq = Square::new(rect);
        sq.keep = Some(Bounds::of(rect));
        TileSquare(sq)
    }

    // The part of a-b in the closed square, of positive length; a stretch along an edge is outside.
    #[inline]
    pub fn segment(&self, a: GridXY, b: GridXY) -> Option<Span> {
        let sq = &self.0;
        sq.inside(a, b).map(|c| Span {
            start: sq.start(a, b, c),
            end: sq.end(a, b, c),
            enters: c.enter.is_some(),
            leaves: c.leave.is_some(),
        })
    }

    // One bit per edge line through `p`: left 1, right 2, top 4, bottom 8.
    #[inline]
    pub fn edge_lines(&self, p: GridXY) -> u8 {
        let sq = &self.0;
        let (x, y) = (i64::from(p.x), i64::from(p.y));
        u8::from(x == sq.x0)
            | u8::from(x == sq.x1) << 1
            | u8::from(y == sq.y0) << 2
            | u8::from(y == sq.y1) << 3
    }

    // The part of a-b of positive length on one edge: that edge's `edge_lines` bit, its ends, and whether the square lies right of a-b.
    pub fn along(&self, a: GridXY, b: GridXY) -> Option<(u8, GridXY, GridXY, bool)> {
        let sq = &self.0;
        let line = self.edge_lines(a) & self.edge_lines(b);
        if line == 0 || a == b {
            return None;
        }
        let bit = line.isolate_lowest_one();
        let (lo, hi, from, to) = if bit & 3 != 0 {
            (sq.y0, sq.y1, a.y.min(b.y), a.y.max(b.y))
        } else {
            (sq.x0, sq.x1, a.x.min(b.x), a.x.max(b.x))
        };
        let (from, to) = (i64::from(from).max(lo), i64::from(to).min(hi));
        if from >= to {
            return None;
        }
        let at = |v: i64| {
            let v = v as i32;
            if bit & 3 != 0 {
                GridXY { x: a.x, y: v }
            } else {
                GridXY { x: v, y: a.y }
            }
        };
        let inward = match bit {
            1 => b.y < a.y,
            2 => b.y > a.y,
            4 => b.x > a.x,
            _ => b.x < a.x,
        };
        Some((bit, at(from), at(to), inward))
    }

    #[inline]
    pub fn depth(&self, p: GridXY, line: u8) -> i64 {
        let sq = &self.0;
        let (x, y) = (i64::from(p.x), i64::from(p.y));
        match line {
            1 => x - sq.x0,
            2 => sq.x1 - x,
            4 => y - sq.y0,
            _ => sq.y1 - y,
        }
    }
}

// Clips a line (no two consecutive points equal, `along` per point) to the half-open `rect`: a stretch
// along a max edge is outside. Crossings are `TileSquare`'s, along at one interpolated in whole numbers
// from the segment's ends in canonical order. `trim` starts the line part way along its first segment
// and ends it part way along its last, as (num, den) of the segment from its first point: real ends,
// as is a crossing of that segment rounded onto the trim point. `goes_on` says the line continues
// before its first and after its last point. Appends each piece with whether its ends are cuts.
pub fn clip_line(
    xy: &[GridXY],
    along: &[u32],
    trim: [Option<(i64, i64)>; 2],
    rect: GridRect,
    goes_on: [bool; 2],
    out: &mut Lines,
) {
    let mut sq = Square::new(rect);
    sq.keep = Some(Bounds::of(rect));
    let Some(last) = xy.len().checked_sub(2) else {
        return;
    };
    let ends_at = [
        trim[0].map(|t| point_at(xy[0], xy[1], t)),
        trim[1].map(|t| point_at(xy[last], xy[last + 1], t)),
    ];
    let close = |out: &mut Lines, start: (usize, bool), cut: bool, i: usize| {
        let cut = cut && (i != last || out.xy.last() != ends_at[1].as_ref());
        end_line(out, start, cut);
    };
    let mut open: Option<(usize, bool)> = None;
    for (i, w) in xy.windows(2).enumerate() {
        let (a, b) = (w[0], w[1]);
        let ends = [along[i], along[i + 1]];
        let Some((c, t_in, t_out)) = sq.line(a, b) else {
            if let Some(start) = open.take() {
                close(out, start, true, i);
            }
            continue;
        };
        let from = trim[0].filter(|&t| i == 0 && !less(t, t_in));
        let to = trim[1].filter(|&t| i == last && !less(t_out, t));
        if !less(from.unwrap_or(t_in), to.unwrap_or(t_out)) {
            if let Some(start) = open.take() {
                close(out, start, false, i);
            }
            continue;
        }
        if open.is_none() {
            let (p, at, cut) = match (from, c.enter) {
                (Some(t), _) => (point_at(a, b, t), along_at(a, b, t, ends), false),
                (None, Some(side)) => (sq.crossing(a, b, side), sq.along(a, b, side, ends), true),
                (None, None) => (a, ends[0], i > 0 || goes_on[0]),
            };
            let first = i == 0 || (i == 1 && c.enter.is_none());
            open = Some((out.xy.len(), cut && (!first || Some(p) != ends_at[0])));
            out.xy.push(p);
            out.along.push(at);
        }
        let (p, at, cut) = match (to, c.leave) {
            (Some(t), _) => (point_at(a, b, t), along_at(a, b, t, ends), Some(false)),
            (None, Some(side)) => (
                sq.crossing(a, b, side),
                sq.along(a, b, side, ends),
                Some(true),
            ),
            (None, None) => (b, ends[1], None),
        };
        if out.xy.last() != Some(&p) {
            out.xy.push(p);
            out.along.push(at);
        }
        if let Some(cut) = cut
            && let Some(start) = open.take()
        {
            close(out, start, cut, i);
        }
    }
    if let Some(start) = open {
        end_line(out, start, goes_on[1]);
    }
}

// The point at parameter `t` of a-b, from its ends in canonical order.
fn point_at(a: GridXY, b: GridXY, (n, d): Ratio) -> GridXY {
    let (p, q, n) = if a <= b { (a, b, n) } else { (b, a, d - n) };
    let [dx, dy] = vector(p, q);
    GridXY {
        x: p.x + round_div(dx, n, d) as i32,
        y: p.y + round_div(dy, n, d) as i32,
    }
}

// The along at parameter `t` of a-b, `along` its ends', from its ends in canonical order.
fn along_at(a: GridXY, b: GridXY, (n, d): Ratio, along: [u32; 2]) -> u32 {
    let (n, [ap, aq]) = if a <= b {
        (n, along)
    } else {
        (d - n, [along[1], along[0]])
    };
    let (ap, aq) = (i64::from(ap), i64::from(aq));
    (ap + round_div(aq - ap, n, d)) as u32
}

fn end_line(out: &mut Lines, (start, first_cut): (usize, bool), last_cut: bool) {
    if out.xy.len() - start >= 2 {
        out.lines.push(start as u32..out.xy.len() as u32);
        out.cuts.push([first_cut, last_cut]);
    } else {
        out.xy.truncate(start);
        out.along.truncate(start);
    }
}

// The points of `xy` (inside 0..=extent) with a point added wherever a segment crosses a line of the
// grid of `across` cells, in order; no two consecutive points equal.
pub fn split_cells(xy: &[GridXY], across: u32, extent: i32, out: &mut Vec<GridXY>) {
    out.clear();
    out.extend(xy.first());
    let step = extent / across as i32;
    for w in xy.windows(2) {
        let (a, b) = (w[0], w[1]);
        let [dx, dy] = vector(a, b);
        let mut xs = grid_crossings(a.x, b.x, step, across).peekable();
        let mut ys = grid_crossings(a.y, b.y, step, across).peekable();
        loop {
            let t = match (xs.peek(), ys.peek()) {
                (None, None) => break,
                (Some(_), None) => xs.next(),
                (None, Some(_)) => ys.next(),
                (Some(&x), Some(&y)) if less(y, x) => ys.next(),
                _ => xs.next(),
            };
            let Some((m, d)) = t else {
                break;
            };
            let p = GridXY {
                x: a.x + round_div(dx, m, d) as i32,
                y: a.y + round_div(dy, m, d) as i32,
            };
            push_new(out, p);
        }
        push_new(out, b);
    }
}

// Where a segment from coordinate `from` to `to` crosses the grid lines strictly between them, as
// (num, den) of its parameter, den > 0, in order along it.
fn grid_crossings(from: i32, to: i32, step: i32, across: u32) -> impl Iterator<Item = (i64, i64)> {
    let (lo, hi) = (from.min(to), from.max(to));
    let first = (lo.div_euclid(step) + 1).max(1);
    let last = (hi - 1).div_euclid(step).min(across as i32 - 1);
    let n = (last - first + 1).max(0);
    let d = i64::from(to) - i64::from(from);
    (0..n).map(move |i| {
        let k = if d > 0 { first + i } else { last - i };
        let m = i64::from(k * step) - i64::from(from);
        if d > 0 { (m, d) } else { (-m, -d) }
    })
}

fn push_new(xy: &mut Vec<GridXY>, p: GridXY) {
    if xy.last() != Some(&p) {
        xy.push(p);
    }
}

fn extend_ring(xy: &mut Vec<GridXY>, start: usize, pts: &[GridXY]) {
    for &p in pts {
        if xy.len() == start || xy.last() != Some(&p) {
            xy.push(p);
        }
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

impl Bounds {
    fn of(r: GridRect) -> Bounds {
        Bounds {
            x0: r.min_x.into(),
            y0: r.min_y.into(),
            x1: r.max_x.into(),
            y1: r.max_y.into(),
        }
    }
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
    fn line(&self, a: GridXY, b: GridXY) -> Option<(Chord, Ratio, Ratio)> {
        let along_max =
            (a.x == b.x && i64::from(a.x) == self.x1) || (a.y == b.y && i64::from(a.y) == self.y1);
        self.span(a, b).filter(|_| !along_max)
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

    // The along at the crossing with `side`, `along` being a-b's ends: the same for a segment and its twin.
    fn along(&self, a: GridXY, b: GridXY, side: Side, along: [u32; 2]) -> u32 {
        let (p, q, [ap, aq]) = if a <= b {
            (a, b, along)
        } else {
            (b, a, [along[1], along[0]])
        };
        let c = self.cut(p, q, side);
        let (ap, aq) = (i64::from(ap), i64::from(aq));
        (ap + round_div(aq - ap, c.m, c.d)) as u32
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

    fn walk(&self, from: i64, to: i64, lap: bool, xy: &mut Vec<GridXY>) {
        let l = self.perimeter();
        let d = to - from + if lap { l } else { 0 };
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
    entry_at: u32,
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
    turned: bool,
}

impl Scratch {
    // The runs of `chains` through the square as fragments, and the rings wholly inside it as candidates.
    fn region(&mut self, xy: &[GridXY], chains: &[Chain], sq: &Square) {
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

    fn order(&mut self, sq: &Square) {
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

    fn counted(&self, w: i32) -> bool {
        let mut c = w;
        (0..=1).contains(&c)
            && self.events.iter().all(|e| {
                c += if e.exit { 1 } else { -1 };
                (0..=1).contains(&c)
            })
    }

    fn closures(&mut self, sq: &Square, w: i32) {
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

    fn square(&mut self, sq: &Square) {
        let start = self.ring_xy.len();
        self.ring_xy.extend(sq.corners().map(|c| c.1));
        seal(&mut self.ring_xy, &mut self.cands, start);
    }

    fn link(&mut self, sq: &Square) {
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

    fn emit(&mut self, out: &mut Rings) -> bool {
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

    fn emit_signed(&mut self, out: &mut Rings) {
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

    fn filled(input: &Chains, rect: GridRect) -> bool {
        let mut out = Rings::default();
        let segments = input.chains.iter().flat_map(|c| {
            let xy = &input.xy[c.xy.start as usize..c.xy.end as usize];
            (0..xy.len()).map(move |i| (xy[i], xy[(i + 1) % xy.len()]))
        });
        let corner = at(rect.min_x, rect.min_y);
        let w = crate::winding_at(corner, segments);
        clip_close(input, rect, w, &mut ClipScratch::default(), &mut out);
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

    // The counting walk and the reference share one corner rule.
    #[test]
    fn clip_close_fills_corner_events_as_winding_at_says() {
        let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
        let mut rng = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let rect = GridRect {
            min_x: 4,
            min_y: 4,
            max_x: 12,
            max_y: 12,
        };
        let mut s = ClipScratch::default();
        let mut out = Rings::default();
        for _ in 0..20_000 {
            let mut input = Chains::default();
            for _ in 0..1 + rng() % 3 {
                let start = input.xy.len();
                let mut p = at(4 * (rng() % 5) as i32, 4 * (rng() % 5) as i32);
                let first = p;
                let mut ring = Vec::new();
                for _ in 0..2 + rng() % 6 {
                    ring.push(p);
                    let (dx, dy) = ((rng() % 3) as i32 - 1, (rng() % 3) as i32 - 1);
                    let k = 2 * (1 + (rng() % 4) as i32);
                    let q = at(p.x + k * dx, p.y + k * dy);
                    if (0..=16).contains(&q.x) && (0..=16).contains(&q.y) {
                        p = q;
                    }
                }
                ring.extend([p, at(first.x, p.y)]);
                ring.dedup();
                while ring.len() > 1 && ring.last() == ring.first() {
                    ring.pop();
                }
                if ring.len() < 3 {
                    continue;
                }
                input.xy.extend(ring);
                input.chains.push(Chain {
                    xy: start as u32..input.xy.len() as u32,
                    closed: true,
                });
            }
            let segments = |xy: &[GridXY], rings: &[Range<u32>]| {
                rings
                    .iter()
                    .flat_map(|r| {
                        let ring = &xy[r.start as usize..r.end as usize];
                        (0..ring.len()).map(|i| (ring[i], ring[(i + 1) % ring.len()]))
                    })
                    .collect::<Vec<_>>()
            };
            let chains: Vec<Range<u32>> = input.chains.iter().map(|c| c.xy.clone()).collect();
            let given = segments(&input.xy, &chains);
            let w = crate::winding_at(at(rect.min_x, rect.min_y), given.iter().copied());
            out.clear();
            clip_close(&input, rect, w, &mut s, &mut out);
            let made = segments(&out.xy, &out.rings);
            for y in rect.min_y..rect.max_y {
                for x in rect.min_x..rect.max_x {
                    let p = at(x, y);
                    assert_eq!(
                        crate::winding_at(p, given.iter().copied()) > 0,
                        crate::winding_at(p, made.iter().copied()) > 0,
                        "{input:?} at {p:?}: {out:?}"
                    );
                }
            }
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
        let square = |lo, hi| GridRect {
            min_x: lo,
            min_y: lo,
            max_x: hi,
            max_y: hi,
        };
        assert!(filled(&input, square(5, 15)), "inside the polygon");
        assert!(!filled(&input, square(40, 50)), "inside its hole");
    }
}
