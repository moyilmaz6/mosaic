use kiln_core::{KeepZoom, Node, WorldXY};

use crate::{CutPiece, PartGeom, PieceSink};

// Pieces of one part per cell of level `grid`, with staircases; adds and moves no vertex. Appends.
// A cell a segment crosses with neither end inside gets a piece with no inside vertex.
pub fn cut(part: &PartGeom, keep: &[KeepZoom], grid: u8, out: &mut PieceSink) {
    let n = part.xy.len();
    if n == 0 {
        return;
    }
    let cell = |i: usize| {
        let c = Node::at(grid, part.xy[i % n]);
        (c.x, c.y)
    };
    // Positions run over three turns of a ring so every staircase window is one plain range.
    let len = if part.closed { 3 * n } else { n };
    let key = |p: usize| keep[p % n];
    let cutter = Cutter {
        part,
        keep,
        grid,
        prev: nearest_smaller(0..len, key, len, -1),
        next: nearest_smaller((0..len).rev(), key, len, len as i32),
    };

    let start = if part.closed {
        (0..n).find(|&i| cell(i) != cell(i + n - 1)).unwrap_or(0)
    } else {
        0
    };
    let end = start + n;
    let (mut cells, mut stair) = (Vec::new(), Vec::new());
    let mut i = start;
    while i < end {
        let c = cell(i);
        let j = (i + 1..end).find(|&j| cell(j) != c).unwrap_or(end);
        cutter.piece(out, &mut stair, c, i, j - i);
        if part.closed || j < n {
            walk(part.xy[(j - 1) % n], part.xy[j % n], grid, &mut cells);
            if let [_, inner @ .., _] = cells.as_slice() {
                for &c in inner {
                    cutter.piece(out, &mut stair, c, j, 0);
                }
            }
        }
        i = j;
    }
}

struct Cutter<'a> {
    part: &'a PartGeom<'a>,
    keep: &'a [KeepZoom],
    grid: u8,
    // Nearest position before / after with a strictly smaller keep-zoom; -1 / len when none.
    prev: Vec<i32>,
    next: Vec<i32>,
}

impl Cutter<'_> {
    // One piece: `count` inside vertices from position `a`, staircases from the vertices around them.
    fn piece(
        &self,
        out: &mut PieceSink,
        stair: &mut Vec<usize>,
        (x, y): (u32, u32),
        a: usize,
        count: usize,
    ) {
        let n = self.part.xy.len();
        let (a, lo, hi) = if self.part.closed {
            let a = a % n + n;
            (a, a + count - n, a + n - 1)
        } else {
            (a, 0, n - 1)
        };
        let first = out.xy.len();

        stair.clear();
        let mut p = a as i32 - 1;
        while p >= lo as i32 {
            stair.push(p as usize);
            p = self.prev[p as usize];
        }
        let left = stair.len();
        stair.reverse();
        stair.extend(a..a + count);
        let mut p = (a + count) as i32;
        while p <= hi as i32 {
            stair.push(p as usize);
            p = self.next[p as usize];
        }
        let right = stair.len() - left - count;

        for &p in stair.iter() {
            let v = p % n;
            out.xy.push(self.part.xy[v]);
            out.keep.push(self.keep[v]);
            out.index.push(self.part.index[v]);
        }
        out.pieces.push(CutPiece {
            node: Node { z: self.grid, x, y },
            offset: self.part.index[a % n],
            left: left as u16,
            right: right as u16,
            xy: first as u32..out.xy.len() as u32,
        });
    }
}

fn nearest_smaller(
    order: impl Iterator<Item = usize>,
    key: impl Fn(usize) -> KeepZoom,
    len: usize,
    none: i32,
) -> Vec<i32> {
    let mut out = vec![none; len];
    let mut stack: Vec<usize> = Vec::new();
    for p in order {
        while stack.last().is_some_and(|&q| key(q) >= key(p)) {
            stack.pop();
        }
        if let Some(&q) = stack.last() {
            out[p] = q as i32;
        }
        stack.push(p);
    }
    out
}

// Every cell (as `Node::at` assigns points) the closed segment a-b has a point in, in order from a's cell to b's.
pub(crate) fn walk(a: WorldXY, b: WorldXY, z: u8, cells: &mut Vec<(u32, u32)>) {
    cells.clear();
    let shift = 32 - u32::from(z);
    let cell = |p: WorldXY| {
        let c = Node::at(z, p);
        (i64::from(c.x), i64::from(c.y))
    };
    let (ax, ay) = (a.x as i64, i64::from(a.y));
    let (dx, dy) = (b.x as i64 - ax, i64::from(b.y) - ay);
    let (sx, sy) = (dx.signum(), dy.signum());
    let (mut cx, mut cy) = cell(a);
    let end = cell(b);
    cells.push((cx as u32, cy as u32));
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
        let tx = i128::from(gap(cx, sx, ax)) * i128::from(dy.abs());
        let ty = i128::from(gap(cy, sy, ay)) * i128::from(dx.abs());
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
        cells.push((cx as u32, cy as u32));
    }
}
