use kiln_core::{GRID_SHIFT, GridXY, Pos};

#[derive(Clone, Debug, Default)]
pub struct WindingScratch {
    // (row, ceil of the crossing's x, sign), then per entry the sum of its row's signs up to it.
    hits: Vec<(u32, i64, i8)>,
    sums: Vec<i32>,
}

// The winding of `segments` at the point just inside `p`, (x + ε, y + ε²); +1 inside a ring with `area2` > 0.
pub fn winding_at(p: GridXY, segments: impl IntoIterator<Item = (GridXY, GridXY)>) -> i32 {
    let p = xy(p);
    segments
        .into_iter()
        .map(|(a, b)| left_of(p, xy(a), xy(b)))
        .sum()
}

// `winding_at(to)` from `w = winding_at(from)`, along from -> (to.x, from.y) -> to: `segments` must hold
// every segment that meets that path.
pub fn winding_step(
    w: i32,
    from: GridXY,
    to: GridXY,
    segments: impl IntoIterator<Item = (GridXY, GridXY)>,
) -> i32 {
    let (f, t) = (xy(from), xy(to));
    let turn = [t[0], f[1]];
    w + segments
        .into_iter()
        .map(|(a, b)| {
            let (a, b) = (xy(a), xy(b));
            let row = left_of(turn, a, b) - left_of(f, a, b);
            row + below(t[0], f[1], a, b) - below(t[0], t[1], a, b)
        })
        .sum::<i32>()
}

// `winding_at` of the closed `ring` at the north-west corner of each cell of `level` (<= 28), appended.
pub fn corner_windings(
    ring: &[Pos],
    cells: impl IntoIterator<Item = [u32; 2]>,
    level: u8,
    s: &mut WindingScratch,
    out: &mut Vec<i8>,
) {
    let shift = 32 - GRID_SHIFT - u32::from(level);
    let size = 1i64 << shift;
    s.hits.clear();
    let n = ring.len();
    for i in 0..n {
        let (a, b) = (ring[i], ring[(i + 1) % n]);
        let (ax, ay) = (i64::from(a[0]), i64::from(a[1]));
        let (dx, dy) = (i64::from(b[0]) - ax, i64::from(b[1]) - ay);
        let (lo, hi) = (ay.min(ay + dy), ay.max(ay + dy));
        // Row lines y with lo <= y < hi: (a.y <= y) != (b.y <= y).
        let sign = if dy < 0 { 1 } else { -1 };
        for r in (lo + size - 1) >> shift..(hi + size - 1) >> shift {
            let (num, den) = (((r << shift) - ay) * dx, dy);
            let (num, den) = if den < 0 { (-num, -den) } else { (num, den) };
            s.hits.push((r as u32, ax - (-num).div_euclid(den), sign));
        }
    }
    s.hits.sort_unstable();
    s.sums.clear();
    let mut prev = None;
    let mut sum = 0;
    for &(r, _, sign) in &s.hits {
        if prev != Some(r) {
            (prev, sum) = (Some(r), 0);
        }
        sum += i32::from(sign);
        s.sums.push(sum);
    }
    out.extend(cells.into_iter().map(|[cx, cy]| {
        let x = i64::from(cx) << shift;
        let row = s.hits.partition_point(|h| h.0 < cy);
        let end = row + s.hits[row..].partition_point(|h| h.0 == cy && h.1 <= x);
        let w = if end > row { s.sums[end - 1] } else { 0 };
        w.clamp(i8::MIN.into(), i8::MAX.into()) as i8
    }));
}

fn xy(p: GridXY) -> [i64; 2] {
    [p.x.into(), p.y.into()]
}

// The signed crossing of a-b with the ray west from p + (ε, ε²): a vertex on the row counts above it.
#[inline]
fn left_of(p: [i64; 2], a: [i64; 2], b: [i64; 2]) -> i32 {
    if (a[1] <= p[1]) == (b[1] <= p[1]) {
        return 0;
    }
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    // (x at the row - p.x) * dy.
    let num = i128::from(a[0] - p[0]) * i128::from(dy) + i128::from(p[1] - a[1]) * i128::from(dx);
    let west = if dy > 0 { num <= 0 } else { num >= 0 };
    match (west, dy < 0) {
        (false, _) => 0,
        (true, true) => 1,
        (true, false) => -1,
    }
}

// a-b crosses the column x + ε below (x + ε, y + ε²): +1 when it runs east, -1 west, 0 otherwise.
#[inline]
fn below(x: i64, y: i64, a: [i64; 2], b: [i64; 2]) -> i32 {
    if (a[0] <= x) == (b[0] <= x) {
        return 0;
    }
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    // (y at the column - y) * dx.
    let num = i128::from(a[1] - y) * i128::from(dx) + i128::from(x - a[0]) * i128::from(dy);
    let rising = dy != 0 && (dx > 0) == (dy > 0);
    let lower = (if dx > 0 { num > 0 } else { num < 0 }) || (num == 0 && rising);
    match (lower, dx > 0) {
        (false, _) => 0,
        (true, true) => 1,
        (true, false) => -1,
    }
}
