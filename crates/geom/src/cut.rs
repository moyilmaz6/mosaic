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

#[cfg(test)]
mod tests {
    use super::*;

    const W: u64 = 1 << 29;

    fn part(points: &[(u64, u64)]) -> Vec<WorldXY> {
        points
            .iter()
            .map(|&(x, y)| WorldXY {
                x: x * W,
                y: (y * W) as u32,
            })
            .collect()
    }

    fn check(points: &[(u64, u64)], keeps: &[i16], closed: bool) {
        let xy = part(points);
        let keep: Vec<KeepZoom> = keeps.iter().map(|&k| KeepZoom(k)).collect();
        let index: Vec<u32> = (0..xy.len() as u32).collect();
        let geom = PartGeom {
            xy: &xy,
            index: &index,
            closed,
        };
        let grid = 2;
        let mut out = PieceSink::default();
        cut(&geom, &keep, grid, &mut out);

        let mut seen = vec![0u32; xy.len()];
        for piece in &out.pieces {
            let (start, end) = (piece.xy.start as usize, piece.xy.end as usize);
            let (left, right) = (usize::from(piece.left), usize::from(piece.right));
            for v in start + left..end - right {
                seen[out.index[v] as usize] += 1;
                assert_eq!(Node::at(grid, out.xy[v]), piece.node);
            }
            let outward = |ks: &[KeepZoom]| ks.windows(2).all(|w| w[0] < w[1]);
            assert!(outward(&out.keep[start..start + left]), "left staircase");
            let mut right_keeps = out.keep[end - right..end].to_vec();
            right_keeps.reverse();
            assert!(outward(&right_keeps), "right staircase");
        }
        assert!(seen.iter().all(|&n| n == 1), "inside counts {seen:?}");
        assert!(
            out.pieces
                .iter()
                .any(|p| p.xy.len() == usize::from(p.left) + usize::from(p.right)),
            "a segment skips a cell"
        );
    }

    // Tiles are rebuilt from pieces and must be exact.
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
        for z in [0u8, 13, 30] {
            let width = 1u64 << (32 - u32::from(z));
            let span = (width * 3 / 2).clamp(32, 1 << 31) & !15;
            let a = WorldXY {
                x: (1 << 32) - span,
                y: 1 << 30,
            };
            let b = WorldXY {
                x: 1 << 32,
                y: (1 << 30) + (span / 2) as u32,
            };
            let mut cells = Vec::new();
            walk(a, b, z, &mut cells);
            let last = (1u32 << z) - 1;
            let (first, end) = (Node::at(z, a), Node::at(z, b));
            assert_eq!(cells.first(), Some(&(first.x, first.y)), "level {z}");
            assert_eq!(cells.last(), Some(&(last, end.y)), "level {z}");
            assert!(cells.iter().all(|&(x, _)| x <= last), "level {z}");
            assert!(
                cells
                    .windows(2)
                    .all(|w| w[0].0.abs_diff(w[1].0) <= 1 && w[0].1.abs_diff(w[1].1) <= 1),
                "level {z}"
            );
        }
    }
}
