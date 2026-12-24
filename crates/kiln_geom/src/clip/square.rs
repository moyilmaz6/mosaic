use std::cmp::Ordering;

use kiln_core::{GridRect, GridXY};

use super::push_new;
use crate::valid::vector;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

#[derive(Clone, Copy)]
pub(super) struct Chord {
    pub(super) enter: Option<Side>,
    pub(super) leave: Option<Side>,
}

#[derive(Clone, Copy)]
pub(super) struct Square {
    rect: GridRect,
    pub(super) x0: i64,
    pub(super) y0: i64,
    pub(super) x1: i64,
    pub(super) y1: i64,
    pub(super) keep: Option<Bounds>,
}

#[derive(Clone, Copy)]
pub(super) struct Bounds {
    x0: i64,
    y0: i64,
    x1: i64,
    y1: i64,
}

impl Bounds {
    pub(super) fn of(r: GridRect) -> Bounds {
        Bounds {
            x0: r.min_x.into(),
            y0: r.min_y.into(),
            x1: r.max_x.into(),
            y1: r.max_y.into(),
        }
    }
}

impl Square {
    pub(super) fn new(rect: GridRect) -> Square {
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
    pub(super) fn inside(&self, a: GridXY, b: GridXY) -> Option<Chord> {
        let x = i64::from(a.x);
        let y = i64::from(a.y);
        let along = (a.x == b.x && (x == self.x0 || x == self.x1))
            || (a.y == b.y && (y == self.y0 || y == self.y1));
        self.chord(a, b).filter(|_| !along)
    }

    // Along a min edge a segment is in, along a max edge out.
    pub(super) fn line(&self, a: GridXY, b: GridXY) -> Option<(Chord, Ratio, Ratio)> {
        let along_max =
            (a.x == b.x && i64::from(a.x) == self.x1) || (a.y == b.y && i64::from(a.y) == self.y1);
        self.span(a, b).filter(|_| !along_max)
    }

    // How far past the rounded crossing the exact one lies, clockwise along the boundary: (num, den), den > 0.
    pub(super) fn past(&self, a: GridXY, b: GridXY, side: Option<Side>) -> (i64, i64) {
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

    pub(super) fn start(&self, a: GridXY, b: GridXY, c: Chord) -> GridXY {
        c.enter.map_or(a, |side| self.crossing(a, b, side))
    }

    pub(super) fn end(&self, a: GridXY, b: GridXY, c: Chord) -> GridXY {
        c.leave.map_or(b, |side| self.crossing(a, b, side))
    }

    // From the end points in canonical order, so a segment and its twin give the same point.
    pub(super) fn crossing(&self, a: GridXY, b: GridXY, side: Side) -> GridXY {
        let (p, q) = if a <= b { (a, b) } else { (b, a) };
        let c = self.cut(p, q, side);
        let (fixed, free) = (c.fixed as i32, self.free(&c) as i32);
        if c.along_x {
            GridXY { x: free, y: fixed }
        } else {
            GridXY { x: fixed, y: free }
        }
    }

    pub(super) fn along(&self, a: GridXY, b: GridXY, side: Side, along: [u32; 2]) -> u32 {
        let (p, q, [ap, aq]) = if a <= b {
            (a, b, along)
        } else {
            (b, a, [along[1], along[0]])
        };
        let c = self.cut(p, q, side);
        let (ap, aq) = (i64::from(ap), i64::from(aq));
        (ap + round_div(aq - ap, c.m, c.d)) as u32
    }

    pub(super) fn perimeter(&self) -> i64 {
        2 * (self.x1 - self.x0 + self.y1 - self.y0)
    }

    pub(super) fn pos(&self, p: GridXY) -> Option<i64> {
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

    pub(super) fn corners(&self) -> [(i64, GridXY); 4] {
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

    pub(super) fn outward(&self, pos: i64) -> [i64; 2] {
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

    pub(super) fn walk(&self, from: i64, to: i64, lap: bool, xy: &mut Vec<GridXY>) {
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

pub(super) type Ratio = (i64, i64);

#[derive(Clone, Copy)]
struct Cut {
    fixed: i64,
    base: i64,
    n: i64,
    m: i64,
    d: i64,
    along_x: bool,
}

pub(super) fn less(a: (i64, i64), b: (i64, i64)) -> bool {
    let small = |v: i64| v.unsigned_abs() < SMALL;
    if small(a.0) && small(a.1) && small(b.0) && small(b.1) {
        return a.0 * b.1 < b.0 * a.1;
    }
    i128::from(a.0) * i128::from(b.1) < i128::from(b.0) * i128::from(a.1)
}

pub(super) fn round_div(n: i64, m: i64, d: i64) -> i64 {
    let small = |v: i64| v.unsigned_abs() < SMALL;
    if small(n) && small(m) && small(d) {
        let (p, d) = if d < 0 { (-(n * m), -d) } else { (n * m, d) };
        return (2 * p + d).div_euclid(2 * d);
    }
    let (p, d) = (i128::from(n) * i128::from(m), i128::from(d));
    let (p, d) = if d < 0 { (-p, -d) } else { (p, d) };
    (2 * p + d).div_euclid(2 * d) as i64
}

pub(super) fn doubled(p: GridXY) -> [i64; 2] {
    [2 * i64::from(p.x), 2 * i64::from(p.y)]
}
