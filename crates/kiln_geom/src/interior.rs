use kiln_core::{GRID_SHIFT, Node, Pos};

use crate::cut::walk;
use crate::winding::{WindingScratch, corner_windings};

#[derive(Clone, Debug, Default)]
pub struct InteriorScratch {
    touched: Vec<u64>,
    cells: Vec<[u32; 2]>,
    stack: Vec<Node>,
    free: Vec<Node>,
    sums: Vec<i32>,
    ring: Vec<i8>,
    winding: WindingScratch,
}

// Whether a polygon within lo..=hi can hold a whole cell of `level`; when not, `interior_nodes` finds none.
#[inline]
pub fn holds_cell(lo: Pos, hi: Pos, level: u8) -> bool {
    let size = 1u32 << (32 - GRID_SHIFT - u32::from(level));
    (0..2).all(|i| lo[i].div_ceil(size) < hi[i] / size)
}

// Maximal nodes at levels <= max_level (<= 28) that no boundary of the rings ending at `ends` touches, with their nonzero winding; appends.
pub fn interior_nodes(
    xy: &[Pos],
    ends: &[u32],
    max_level: u8,
    s: &mut InteriorScratch,
    out: &mut Vec<(Node, i8)>,
) {
    let m = u32::from(max_level);
    let rings = || {
        ends.iter().scan(0, |start, &end| {
            let ring = &xy[*start as usize..end as usize];
            *start = end;
            Some(ring)
        })
    };

    // Cells of max_level the boundary has a point in, as Morton keys; a node is touched when one
    // of its cells is.
    s.touched.clear();
    for ring in rings() {
        for (&a, &b) in ring.iter().zip(ring.iter().cycle().skip(1)) {
            walk(a, b, max_level, &mut s.cells);
            s.touched.extend(s.cells.iter().map(|&[x, y]| morton(x, y)));
        }
    }
    s.touched.sort_unstable();
    s.touched.dedup();
    if s.touched.is_empty() {
        return;
    }

    s.free.clear();
    s.stack.clear();
    s.stack.push(Node::root());
    while let Some(node) = s.stack.pop() {
        let depth = 2 * (m - u32::from(node.z));
        let first = morton(node.x, node.y) << depth;
        let i = s.touched.partition_point(|&k| k < first);
        if !s.touched.get(i).is_some_and(|&k| k < first + (1 << depth)) {
            s.free.push(node);
        } else if node.z < max_level {
            let (z, x, y) = (node.z + 1, 2 * node.x, 2 * node.y);
            s.stack
                .extend([(1, 1), (0, 1), (1, 0), (0, 0)].map(|(dx, dy)| Node {
                    z,
                    x: x + dx,
                    y: y + dy,
                }));
        }
    }

    s.sums.clear();
    s.sums.resize(s.free.len(), 0);
    for ring in rings() {
        s.ring.clear();
        let corners = s.free.iter().map(|n| {
            let up = m - u32::from(n.z);
            [n.x << up, n.y << up]
        });
        corner_windings(ring, corners, max_level, &mut s.winding, &mut s.ring);
        for (sum, &w) in s.sums.iter_mut().zip(&s.ring) {
            *sum += i32::from(w);
        }
    }
    out.extend(
        s.free
            .iter()
            .zip(&s.sums)
            .filter(|(_, w)| **w != 0)
            .map(|(&n, &w)| (n, w.clamp(i8::MIN.into(), i8::MAX.into()) as i8)),
    );
}

fn morton(x: u32, y: u32) -> u64 {
    let spread = |v: u32| {
        let mut v = u64::from(v);
        v = (v | (v << 16)) & 0x0000_FFFF_0000_FFFF;
        v = (v | (v << 8)) & 0x00FF_00FF_00FF_00FF;
        v = (v | (v << 4)) & 0x0F0F_0F0F_0F0F_0F0F;
        v = (v | (v << 2)) & 0x3333_3333_3333_3333;
        (v | (v << 1)) & 0x5555_5555_5555_5555
    };
    spread(x) | (spread(y) << 1)
}

#[cfg(test)]
mod tests {
    use kiln_core::{BASE_LEVEL, GridXY};

    use super::*;
    use crate::winding_at;

    // The windings the store writes are the ones the bake reads.
    #[test]
    fn interior_reference_equals_winding_at_for_self_overlapping_rings() {
        let cell = 1u32 << (32 - GRID_SHIFT - u32::from(BASE_LEVEL));
        let base = 1000 * cell;
        let ring = |pts: &[(u32, u32)]| -> Vec<Pos> {
            pts.iter()
                .map(|&(x, y)| [base + x * cell, base + y * cell])
                .collect()
        };
        let twice = ring(&[
            (0, 0),
            (10, 0),
            (10, 10),
            (0, 10),
            (3, 3),
            (7, 3),
            (7, 7),
            (3, 7),
        ]);
        let figure8 = ring(&[(0, 0), (40, 0), (0, 40), (40, 40)]);
        let mut s = InteriorScratch::default();
        for (xy, lobe) in [(twice, 2), (figure8, -1)] {
            let mut nodes = Vec::new();
            interior_nodes(&xy, &[xy.len() as u32], BASE_LEVEL, &mut s, &mut nodes);
            let segments = || {
                (0..xy.len()).map(|i| {
                    let g = |p: Pos| GridXY {
                        x: p[0] as i32,
                        y: p[1] as i32,
                    };
                    (g(xy[i]), g(xy[(i + 1) % xy.len()]))
                })
            };
            assert!(
                nodes.iter().any(|&(_, w)| i32::from(w) == lobe),
                "{nodes:?}"
            );
            for &(n, w) in &nodes {
                let size = cell << (BASE_LEVEL - n.z);
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let p = GridXY {
                        x: ((n.x + dx) * size - dx) as i32,
                        y: ((n.y + dy) * size - dy) as i32,
                    };
                    assert_eq!(i32::from(w), winding_at(p, segments()), "{n:?}");
                }
            }
        }
    }
}
