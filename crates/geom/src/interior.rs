use kiln_core::{Node, WorldXY};

use crate::PolygonGeom;
use crate::cut::walk;

// Maximal nodes at levels <= max_level wholly inside the polygon, on its stored geometry. Appends.
pub fn interior_nodes(polygon: &PolygonGeom, max_level: u8, out: &mut Vec<Node>) {
    let m = u32::from(max_level);
    let shift = 32 - m;
    let segments = || {
        polygon.rings.iter().flat_map(|r| {
            let ring = &polygon.xy[r.start as usize..r.end as usize];
            ring.iter()
                .zip(ring.iter().cycle().skip(1))
                .map(|(&a, &b)| (a, b))
        })
    };

    // Cells of max_level the boundary has a point in, as Morton keys; a node is touched when one
    // of its cells is.
    let mut touched = Vec::new();
    let mut cells = Vec::new();
    for (a, b) in segments() {
        walk(a, b, max_level, &mut cells);
        touched.extend(cells.iter().map(|&(x, y)| morton(x, y)));
    }
    touched.sort_unstable();
    touched.dedup();
    if touched.is_empty() {
        return;
    }

    let rows = Crossings::new(segments, shift);
    let mut stack = vec![Node::root()];
    while let Some(node) = stack.pop() {
        let depth = 2 * (m - u32::from(node.z));
        let first = morton(node.x, node.y) << depth;
        let i = touched.partition_point(|&k| k < first);
        if touched.get(i).is_some_and(|&k| k < first + (1 << depth)) {
            if node.z < max_level {
                let (z, x, y) = (node.z + 1, 2 * node.x, 2 * node.y);
                stack.extend([(1, 1), (0, 1), (1, 0), (0, 0)].map(|(dx, dy)| Node {
                    z,
                    x: x + dx,
                    y: y + dy,
                }));
            }
        } else if rows.inside(
            i64::from(node.y) << (m - u32::from(node.z)),
            i64::from(node.x) << (32 - u32::from(node.z)),
        ) {
            out.push(node);
        }
    }
}

// Boundary crossings of each row line y = r << shift, as floor(x), sorted per row.
struct Crossings {
    first_row: i64,
    starts: Vec<usize>,
    xs: Vec<i64>,
}

impl Crossings {
    fn new<I: Iterator<Item = (WorldXY, WorldXY)>>(segments: impl Fn() -> I, shift: u32) -> Self {
        let size = 1i64 << shift;
        let up = |y: i64| (y + size - 1) >> shift;
        // A segment crosses row lines in [min y, max y): the even-odd rule, vertices counted once.
        let rows = |(a, b): (WorldXY, WorldXY)| {
            let (lo, hi) = (a.y.min(b.y), a.y.max(b.y));
            up(i64::from(lo))..up(i64::from(hi))
        };
        let (first_row, last_row) = segments().fold((i64::MAX, i64::MIN), |(f, l), s| {
            let r = rows(s);
            (f.min(r.start), l.max(r.end))
        });
        if first_row >= last_row {
            return Crossings {
                first_row: 0,
                starts: vec![0],
                xs: Vec::new(),
            };
        }

        let mut starts = vec![0usize; (last_row - first_row + 1) as usize];
        for r in segments().flat_map(rows) {
            starts[(r - first_row + 1) as usize] += 1;
        }
        for i in 1..starts.len() {
            starts[i] += starts[i - 1];
        }
        let mut fill = starts.clone();
        let mut xs = vec![0i64; starts[starts.len() - 1]];
        for (a, b) in segments() {
            let (ax, ay) = (i128::from(a.x), i128::from(a.y));
            let (dx, dy) = (i128::from(b.x) - ax, i128::from(b.y) - ay);
            for r in rows((a, b)) {
                let num = (i128::from(r << shift) - ay) * dx * dy.signum();
                let x = ax + num.div_euclid(dy.abs());
                let slot = &mut fill[(r - first_row) as usize];
                xs[*slot] = x as i64;
                *slot += 1;
            }
        }
        for w in starts.windows(2) {
            xs[w[0]..w[1]].sort_unstable();
        }
        Crossings {
            first_row,
            starts,
            xs,
        }
    }

    // Even-odd parity of the boundary crossings right of (x, row line), a point off the boundary.
    fn inside(&self, row: i64, x: i64) -> bool {
        let r = row - self.first_row;
        if r < 0 || r as usize + 1 >= self.starts.len() {
            return false;
        }
        let row = &self.xs[self.starts[r as usize]..self.starts[r as usize + 1]];
        (row.len() - row.partition_point(|&c| c < x)) % 2 == 1
    }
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
