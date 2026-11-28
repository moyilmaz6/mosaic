use kiln_core::{GRID_SHIFT, KeepZoom, Node, Pos};

// A ring (unclosed, oriented) or a line; `index` is each vertex's part-vertex index (unstored vertices dropped); `along` is empty for a ring.
#[derive(Clone, Copy, Debug)]
pub struct Part<'a> {
    pub xy: &'a [Pos],
    pub index: &'a [u32],
    pub keep: &'a [KeepZoom],
    pub along: &'a [u32],
    pub closed: bool,
}

// [left staircase][inside][right staircase], all in part direction; start..end indexes the cut's output.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CutPiece {
    pub cell: [u32; 2],
    // Part-vertex index of the first vertex after the left staircase: the first inside vertex,
    // or, with no inside vertex, the first right-staircase vertex.
    pub offset: u32,
    pub left: u16,
    pub right: u16,
    pub start: u32,
    pub end: u32,
}

#[derive(Clone, Debug, Default)]
pub struct CutScratch {
    pub pieces: Vec<CutPiece>,
    cell: Vec<[u32; 2]>,
    prev: Vec<i32>,
    next: Vec<i32>,
    stack: Vec<u32>,
    walk: Vec<[u32; 2]>,
}

// Pieces per cell of level `grid` (<= 28) into `s.pieces`, vertices appended to xy, keep and along; a crossed cell with no vertex gets staircases only.
pub fn cut(
    part: Part<'_>,
    grid: u8,
    s: &mut CutScratch,
    xy: &mut Vec<Pos>,
    keep: &mut Vec<KeepZoom>,
    along: &mut Vec<u32>,
) {
    let CutScratch {
        pieces,
        cell,
        prev,
        next,
        stack,
        walk: cells,
    } = s;
    pieces.clear();
    let n = part.xy.len();
    if n == 0 {
        return;
    }
    cell.clear();
    cell.extend(part.xy.iter().map(|&p| cell_of(grid, p)));
    if cell.iter().all(|&c| c == cell[0]) {
        let start = xy.len() as u32;
        xy.extend_from_slice(part.xy);
        keep.extend_from_slice(part.keep);
        along.extend_from_slice(part.along);
        pieces.push(CutPiece {
            cell: cell[0],
            offset: part.index[0],
            left: 0,
            right: 0,
            start,
            end: xy.len() as u32,
        });
        return;
    }

    if !part.closed {
        let key = |p: usize| part.keep[p];
        nearest_smaller(0..n, key, -1, stack, prev);
        nearest_smaller((0..n).rev(), key, n as i32, stack, next);
    }
    let mut out = Out {
        part,
        prev,
        next,
        pieces,
        xy,
        keep,
        along,
    };

    let start = if part.closed {
        (0..n)
            .find(|&i| cell[i] != cell[(i + n - 1) % n])
            .unwrap_or(0)
    } else {
        0
    };
    let end = start + n;
    let mut i = start;
    while i < end {
        let c = cell[i % n];
        let j = (i + 1..end).find(|&j| cell[j % n] != c).unwrap_or(end);
        out.piece(c, i, j - i);
        if part.closed || j < n {
            walk(part.xy[(j - 1) % n], part.xy[j % n], grid, cells);
            if let [_, inner @ .., _] = cells.as_slice() {
                for &c in inner {
                    out.piece(c, j, 0);
                }
            }
        }
        i = j;
    }
}

struct Out<'a, 'p> {
    part: Part<'p>,
    // Nearest position before / after with a strictly smaller keep-zoom; -1 / len when none.
    prev: &'a [i32],
    next: &'a [i32],
    pieces: &'a mut Vec<CutPiece>,
    xy: &'a mut Vec<Pos>,
    keep: &'a mut Vec<KeepZoom>,
    along: &'a mut Vec<u32>,
}

impl Out<'_, '_> {
    // One piece: `count` inside vertices from position `a`, staircases from the vertices around them.
    fn piece(&mut self, cell: [u32; 2], a: usize, count: usize) {
        let n = self.part.xy.len();
        let (a, lo, hi) = if self.part.closed {
            let a = a % n + n;
            (a, a + count - n, a + n - 1)
        } else {
            (a, 0, n - 1)
        };
        let (first, first_along) = (self.xy.len(), self.along.len());
        let push = |out: &mut Self, p: usize| {
            out.xy.push(out.part.xy[p % n]);
            out.keep.push(out.part.keep[p % n]);
            if let Some(&a) = out.part.along.get(p % n) {
                out.along.push(a);
            }
        };

        let closed = self.part.closed;
        let mut p = a as i32 - 1;
        while p >= lo as i32 {
            push(self, p as usize);
            p = if closed { -1 } else { self.prev[p as usize] };
        }
        let left = self.xy.len() - first;
        self.xy[first..].reverse();
        self.keep[first..].reverse();
        self.along[first_along..].reverse();
        for p in a..a + count {
            push(self, p);
        }
        let inside = self.xy.len();
        let mut p = (a + count) as i32;
        while p <= hi as i32 {
            push(self, p as usize);
            p = if closed {
                i32::MAX
            } else {
                self.next[p as usize]
            };
        }
        self.pieces.push(CutPiece {
            cell,
            offset: self.part.index[a % n],
            left: left as u16,
            right: (self.xy.len() - inside) as u16,
            start: first as u32,
            end: self.xy.len() as u32,
        });
    }
}

fn nearest_smaller(
    order: impl ExactSizeIterator<Item = usize>,
    key: impl Fn(usize) -> KeepZoom,
    none: i32,
    stack: &mut Vec<u32>,
    out: &mut Vec<i32>,
) {
    out.clear();
    out.resize(order.len(), none);
    stack.clear();
    for p in order {
        while stack.last().is_some_and(|&q| key(q as usize) >= key(p)) {
            stack.pop();
        }
        if let Some(&q) = stack.last() {
            out[p] = q as i32;
        }
        stack.push(p as u32);
    }
}

// The cell of level z (<= 28) that holds p, as `Node::at` assigns points.
#[inline]
pub(crate) fn cell_of(z: u8, p: Pos) -> [u32; 2] {
    let c = Node::at(z, p.into());
    [c.x, c.y]
}

// Every cell of level z (<= 28) the closed segment a-b has a point in, in order from a's cell to b's.
pub fn walk(a: Pos, b: Pos, z: u8, cells: &mut Vec<[u32; 2]>) {
    cells.clear();
    let shift = 32 - GRID_SHIFT - u32::from(z);
    let cell = |p: Pos| {
        let [x, y] = cell_of(z, p);
        (i64::from(x), i64::from(y))
    };
    let (ax, ay) = (i64::from(a[0]), i64::from(a[1]));
    let (dx, dy) = (i64::from(b[0]) - ax, i64::from(b[1]) - ay);
    let (sx, sy) = (dx.signum(), dy.signum());
    let (mut cx, mut cy) = cell(a);
    let end = cell(b);
    cells.push([cx as u32, cy as u32]);
    while (cx, cy) != end {
        // Distance along each axis to the boundary where the cell changes: entering a higher
        // cell happens at the boundary, entering a lower one just after it.
        let gap = |c: i64, s: i64, from: i64| {
            if s > 0 {
                ((c + 1) << shift) - from
            } else {
                from - (c << shift)
            }
        };
        let tx = gap(cx, sx, ax) * dy.abs();
        let ty = gap(cy, sy, ay) * dx.abs();
        let (step_x, step_y) = match (sx, sy) {
            (0, _) => (false, true),
            (_, 0) => (true, false),
            _ if tx < ty => (true, false),
            _ if ty < tx => (false, true),
            // At a corner the point itself takes the higher cell on each rising axis.
            _ if sx == sy => (true, true),
            _ => (sx > 0, sy > 0),
        };
        // The world's east edge is no cell boundary: an axis never steps past its end cell.
        cx += sx * i64::from(step_x && cx != end.0);
        cy += sy * i64::from(step_y && cy != end.1);
        cells.push([cx as u32, cy as u32]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: u32 = 1 << 25;

    fn check(points: &[(u32, u32)], keeps: &[i16], closed: bool) {
        let xy: Vec<Pos> = points.iter().map(|&(x, y)| [x * W, y * W]).collect();
        let keep: Vec<KeepZoom> = keeps.iter().map(|&k| KeepZoom(k)).collect();
        let index: Vec<u32> = (0..xy.len() as u32).collect();
        let along: Vec<u32> = if closed {
            Vec::new()
        } else {
            index.iter().map(|&i| 1000 * i + 7).collect()
        };
        let part = Part {
            xy: &xy,
            index: &index,
            keep: &keep,
            along: &along,
            closed,
        };
        let grid = 2;
        let (mut s, mut out_xy, mut out_keep) = (CutScratch::default(), Vec::new(), Vec::new());
        let mut out_along = Vec::new();
        cut(
            part,
            grid,
            &mut s,
            &mut out_xy,
            &mut out_keep,
            &mut out_along,
        );
        if closed {
            assert!(out_along.is_empty());
        } else {
            assert_eq!(out_along.len(), out_xy.len());
            for (p, a) in out_xy.iter().zip(&out_along) {
                let source = xy.iter().position(|q| q == p).unwrap();
                assert_eq!(*a, along[source], "vertex {p:?} carries its source's along");
            }
        }

        let n = xy.len();
        let mut seen = vec![0u32; n];
        for piece in &s.pieces {
            let (start, end) = (piece.start as usize, piece.end as usize);
            let (left, right) = (usize::from(piece.left), usize::from(piece.right));
            for (k, v) in (start + left..end - right).enumerate() {
                seen[(piece.offset as usize + k) % n] += 1;
                assert_eq!(cell_of(grid, out_xy[v]), piece.cell);
            }
            let outward = |ks: &[KeepZoom]| ks.windows(2).all(|w| w[0] < w[1]);
            assert!(outward(&out_keep[start..start + left]), "left staircase");
            let mut right_keeps = out_keep[end - right..end].to_vec();
            right_keeps.reverse();
            assert!(outward(&right_keeps), "right staircase");
        }
        assert!(seen.iter().all(|&n| n == 1), "inside counts {seen:?}");
        assert!(
            s.pieces
                .iter()
                .any(|p| (p.end - p.start) as usize == usize::from(p.left) + usize::from(p.right)),
            "a segment skips a cell"
        );
    }

    // Tiles are rebuilt from pieces and must be exact, along included.
    #[test]
    fn every_vertex_is_in_one_piece_and_staircases_fall_outward() {
        let ring = [(1, 1), (5, 1), (6, 3), (6, 6), (2, 6), (1, 4)];
        check(&ring, &[0, 160, 80, 240, 48, 112], true);
        let line = [(1, 1), (7, 1), (7, 7), (1, 7), (1, 3), (5, 3)];
        check(&line, &[0, 96, 32, 160, 16, 64], false);
    }

    // The 180° rule: an error here loops or wraps shapes across the world.
    #[test]
    fn a_segment_ending_on_the_east_edge_ends_in_the_last_column() {
        const EAST: u32 = 1 << 28;
        for z in [0u8, 13, 28] {
            let width = 1u32 << (28 - u32::from(z));
            let span = (width / 2 * 3).clamp(2, 1 << 27);
            let a = [EAST - span, 1 << 26];
            let b = [EAST, (1 << 26) + span / 2];
            let mut cells = Vec::new();
            walk(a, b, z, &mut cells);
            let last = (1u32 << z) - 1;
            let (first, end) = (cell_of(z, a), cell_of(z, b));
            assert_eq!(cells.first(), Some(&first), "level {z}");
            assert_eq!(cells.last(), Some(&[last, end[1]]), "level {z}");
            assert!(cells.iter().all(|&[x, _]| x <= last), "level {z}");
            assert!(
                cells
                    .windows(2)
                    .all(|w| w[0][0].abs_diff(w[1][0]) <= 1 && w[0][1].abs_diff(w[1][1]) <= 1),
                "level {z}"
            );
        }
    }
}
