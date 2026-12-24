use kiln_core::{GridRect, GridXY};

use super::push_new;
use super::square::{Bounds, Ratio, Square, less, round_div};
use crate::Lines;
use crate::valid::vector;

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

    // That edge's `edge_lines` bit, the part's ends, and whether the square lies right of a-b.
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

// `along` per point is when arrived and when left, drawn with the latter; `trim` cuts the first and last segment.
pub fn clip_line(
    xy: &[GridXY],
    along: &[[u32; 2]],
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
        let ends = [along[i][1], along[i + 1][0]];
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
            (None, None) => (b, along[i + 1][1], None),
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

fn point_at(a: GridXY, b: GridXY, (n, d): Ratio) -> GridXY {
    let (p, q, n) = if a <= b { (a, b, n) } else { (b, a, d - n) };
    let [dx, dy] = vector(p, q);
    GridXY {
        x: p.x + round_div(dx, n, d) as i32,
        y: p.y + round_div(dy, n, d) as i32,
    }
}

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

// `xy` (inside 0..=extent) with a point added wherever a segment crosses a line of the grid of `across` cells.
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
