use kiln_core::{GRID_SHIFT, Node, Pos};

use crate::cut::walk;

#[derive(Clone, Debug, Default)]
pub struct InteriorScratch {
    touched: Vec<u64>,
    cells: Vec<[u32; 2]>,
    stack: Vec<Node>,
    starts: Vec<usize>,
    fill: Vec<usize>,
    xs: Vec<i64>,
}

// Whether a polygon within lo..=hi can hold a whole cell of `level`; when not, `interior_nodes` finds none.
#[inline]
pub fn holds_cell(lo: Pos, hi: Pos, level: u8) -> bool {
    let size = 1u32 << (32 - GRID_SHIFT - u32::from(level));
    (0..2).all(|i| lo[i].div_ceil(size) < hi[i] / size)
}

// Maximal nodes at levels <= max_level (<= 28) wholly inside the polygon whose rings end at `ends` (outer first). Appends.
pub fn interior_nodes(
    xy: &[Pos],
    ends: &[u32],
    max_level: u8,
    s: &mut InteriorScratch,
    out: &mut Vec<Node>,
) {
    let m = u32::from(max_level);
    let shift = 32 - GRID_SHIFT - m;
    let segments = || {
        ends.iter()
            .scan(0, |start, &end| {
                let ring = &xy[*start as usize..end as usize];
                *start = end;
                Some(ring)
            })
            .flat_map(|ring| {
                ring.iter()
                    .zip(ring.iter().cycle().skip(1))
                    .map(|(&a, &b)| (a, b))
            })
    };

    // Cells of max_level the boundary has a point in, as Morton keys; a node is touched when one
    // of its cells is.
    s.touched.clear();
    for (a, b) in segments() {
        walk(a, b, max_level, &mut s.cells);
        s.touched.extend(s.cells.iter().map(|&[x, y]| morton(x, y)));
    }
    s.touched.sort_unstable();
    s.touched.dedup();
    if s.touched.is_empty() {
        return;
    }

    let first_row = crossings(segments, shift, s);
    s.stack.clear();
    s.stack.push(Node::root());
    while let Some(node) = s.stack.pop() {
        let depth = 2 * (m - u32::from(node.z));
        let first = morton(node.x, node.y) << depth;
        let i = s.touched.partition_point(|&k| k < first);
        if s.touched.get(i).is_some_and(|&k| k < first + (1 << depth)) {
            if node.z < max_level {
                let (z, x, y) = (node.z + 1, 2 * node.x, 2 * node.y);
                s.stack
                    .extend([(1, 1), (0, 1), (1, 0), (0, 0)].map(|(dx, dy)| Node {
                        z,
                        x: x + dx,
                        y: y + dy,
                    }));
            }
        } else if inside(
            s,
            first_row,
            i64::from(node.y) << (m - u32::from(node.z)),
            i64::from(node.x) << (32 - GRID_SHIFT - u32::from(node.z)),
        ) {
            out.push(node);
        }
    }
}

// Boundary crossings of each row line y = r << shift as floor(x), sorted per row in s.xs; returns the first row.
fn crossings<I: Iterator<Item = (Pos, Pos)>>(
    segments: impl Fn() -> I,
    shift: u32,
    s: &mut InteriorScratch,
) -> i64 {
    let size = 1i64 << shift;
    let up = |y: i64| (y + size - 1) >> shift;
    // A segment crosses row lines in [min y, max y): the even-odd rule, vertices counted once.
    let rows = |(a, b): (Pos, Pos)| {
        let (lo, hi) = (a[1].min(b[1]), a[1].max(b[1]));
        up(i64::from(lo))..up(i64::from(hi))
    };
    let (first_row, last_row) = segments().fold((i64::MAX, i64::MIN), |(f, l), seg| {
        let r = rows(seg);
        (f.min(r.start), l.max(r.end))
    });
    s.starts.clear();
    s.xs.clear();
    if first_row >= last_row {
        s.starts.push(0);
        return 0;
    }

    s.starts.resize((last_row - first_row + 1) as usize, 0);
    for r in segments().flat_map(rows) {
        s.starts[(r - first_row + 1) as usize] += 1;
    }
    for i in 1..s.starts.len() {
        s.starts[i] += s.starts[i - 1];
    }
    s.fill.clear();
    s.fill.extend_from_slice(&s.starts);
    s.xs.resize(s.starts[s.starts.len() - 1], 0);
    for (a, b) in segments() {
        let (ax, ay) = (i64::from(a[0]), i64::from(a[1]));
        let (dx, dy) = (i64::from(b[0]) - ax, i64::from(b[1]) - ay);
        for r in rows((a, b)) {
            let num = ((r << shift) - ay) * dx * dy.signum();
            let slot = &mut s.fill[(r - first_row) as usize];
            s.xs[*slot] = ax + num.div_euclid(dy.abs());
            *slot += 1;
        }
    }
    for w in s.starts.windows(2) {
        s.xs[w[0]..w[1]].sort_unstable();
    }
    first_row
}

// Even-odd parity of the boundary crossings right of (x, row line), a point off the boundary.
fn inside(s: &InteriorScratch, first_row: i64, row: i64, x: i64) -> bool {
    let r = row - first_row;
    if r < 0 || r as usize + 1 >= s.starts.len() {
        return false;
    }
    let row = &s.xs[s.starts[r as usize]..s.starts[r as usize + 1]];
    (row.len() - row.partition_point(|&c| c < x)) % 2 == 1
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
