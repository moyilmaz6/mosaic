// Boxes in device pixels: left, top, right, bottom.
pub(crate) type Rect = [f64; 4];

pub(crate) const NO_OWNER: u32 = u32::MAX;
// Marks the owner of a name's box when the name sits off its point.
pub(crate) const MOVED: u32 = 1 << 31;

pub(crate) fn grow(r: Rect, by: f64) -> Rect {
    [r[0] - by, r[1] - by, r[2] + by, r[3] + by]
}

// `grow(r, by)` scaled by `k` about its centre; exactly `grow(r, by)` where `k` is 1.
pub(crate) fn spread(r: Rect, by: f64, k: f64) -> Rect {
    let [left, top, right, bottom] = grow(r, by);
    let (dx, dy) = (
        (right - left) * (k - 1.0) / 2.0,
        (bottom - top) * (k - 1.0) / 2.0,
    );
    [left - dx, top - dy, right + dx, bottom + dy]
}

pub(crate) fn widen(r: Rect, by: f64) -> Rect {
    [r[0] - by, r[1], r[2] + by, r[3]]
}

// A box's shorter side.
pub(crate) fn side(r: Rect) -> f64 {
    (r[2] - r[0]).min(r[3] - r[1])
}

pub(crate) fn join(a: Rect, b: Rect) -> Rect {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

pub(crate) fn contains(r: Rect, at: [f64; 2]) -> bool {
    (r[0]..=r[2]).contains(&at[0]) && (r[1]..=r[3]).contains(&at[1])
}

fn overlaps(a: Rect, b: Rect) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

pub(crate) fn bounds(points: &[[f64; 2]]) -> Rect {
    let mut b = [
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    ];
    for &[x, y] in points {
        b = [b[0].min(x), b[1].min(y), b[2].max(x), b[3].max(y)];
    }
    b
}

// Whether `r` overlaps a convex polygon, wound as `vec::hull` gives it, whose bounding box is `bbox`.
pub(crate) fn overlaps_convex(r: Rect, poly: &[[f64; 2]], bbox: Rect) -> bool {
    if !overlaps(r, bbox) {
        return false;
    }
    let corners = [[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]];
    let apart = poly.iter().zip(poly.iter().cycle().skip(1)).any(|(a, b)| {
        let n = [b[1] - a[1], a[0] - b[0]];
        corners
            .iter()
            .all(|p| n[0] * (p[0] - a[0]) + n[1] * (p[1] - a[1]) >= 0.0)
    });
    !apart
}

// The boxes placed so far, in square cells over an area of the screen; a box outside it lands in the edge cells.
#[derive(Default)]
pub(crate) struct Grid {
    origin: [f64; 2],
    cell: f64,
    cols: usize,
    rows: usize,
    cells: Vec<Vec<u32>>,
    boxes: Vec<(Rect, u32)>,
}

impl Grid {
    pub(crate) fn new(area: Rect, cell: f64) -> Grid {
        let mut grid = Grid::default();
        grid.reset(area, cell);
        grid
    }

    pub(crate) fn reset(&mut self, area: Rect, cell: f64) {
        self.cell = cell.max(1.0);
        self.cols = ((area[2] - area[0]) / self.cell).ceil().max(1.0) as usize;
        self.rows = ((area[3] - area[1]) / self.cell).ceil().max(1.0) as usize;
        self.origin = [area[0], area[1]];
        self.cells.iter_mut().for_each(Vec::clear);
        self.cells.resize_with(self.cols * self.rows, Vec::new);
        self.boxes.clear();
    }

    fn span(&self, r: Rect) -> ([usize; 2], [usize; 2]) {
        let at =
            |v: f64, o: f64, n: usize| (((v - o) / self.cell).floor().max(0.0) as usize).min(n - 1);
        (
            [
                at(r[0], self.origin[0], self.cols),
                at(r[2], self.origin[0], self.cols),
            ],
            [
                at(r[1], self.origin[1], self.rows),
                at(r[3], self.origin[1], self.rows),
            ],
        )
    }

    // Whether `r` overlaps a placed box, leaving out those of `ignore`.
    pub(crate) fn hits(&self, r: Rect, ignore: u32) -> bool {
        self.hits_owned(r, |owner| ignore == NO_OWNER || owner != ignore)
    }

    // Whether `r` overlaps a placed box whose owner `counts`.
    pub(crate) fn hits_owned(&self, r: Rect, counts: impl Fn(u32) -> bool) -> bool {
        let ([x0, x1], [y0, y1]) = self.span(r);
        (y0..=y1).any(|y| {
            (x0..=x1).any(|x| {
                self.cells[y * self.cols + x].iter().any(|&b| {
                    let (placed, owner) = self.boxes[b as usize];
                    counts(owner) && overlaps(placed, r)
                })
            })
        })
    }

    // The least owner above `after` among the placed boxes `r` overlaps.
    pub(crate) fn first_after(&self, r: Rect, after: u32) -> Option<u32> {
        let ([x0, x1], [y0, y1]) = self.span(r);
        (y0..=y1)
            .flat_map(|y| (x0..=x1).map(move |x| y * self.cols + x))
            .flat_map(|c| &self.cells[c])
            .filter_map(|&b| {
                let (placed, owner) = self.boxes[b as usize];
                (owner > after && overlaps(placed, r)).then_some(owner)
            })
            .min()
    }

    // The owners of the boxes in the cells `r` spans, some more than once.
    pub(crate) fn near(&self, r: Rect) -> impl Iterator<Item = u32> + '_ {
        let ([x0, x1], [y0, y1]) = self.span(r);
        (y0..=y1)
            .flat_map(move |y| (x0..=x1).map(move |x| y * self.cols + x))
            .flat_map(|c| &self.cells[c])
            .map(|&b| self.boxes[b as usize].1)
    }

    pub(crate) fn insert(&mut self, r: Rect, owner: u32) {
        let index = self.boxes.len() as u32;
        self.boxes.push((r, owner));
        let ([x0, x1], [y0, y1]) = self.span(r);
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.cells[y * self.cols + x].push(index);
            }
        }
    }
}
