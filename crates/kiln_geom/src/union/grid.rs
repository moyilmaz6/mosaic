use kiln_core::GridXY;

#[derive(Default)]
pub(super) struct Grid {
    pub(super) lo: GridXY,
    size: i64,
    pub(super) nx: usize,
    start: Vec<u32>,
    fill: Vec<u32>,
    items: Vec<u32>,
}

impl Grid {
    pub(super) fn build(&mut self, n: usize, bounds: impl Fn(usize) -> (GridXY, GridXY)) {
        let mut lo = GridXY {
            x: i32::MAX,
            y: i32::MAX,
        };
        let mut hi = GridXY {
            x: i32::MIN,
            y: i32::MIN,
        };
        for i in 0..n {
            let (a, b) = bounds(i);
            lo = GridXY {
                x: lo.x.min(a.x),
                y: lo.y.min(a.y),
            };
            hi = GridXY {
                x: hi.x.max(b.x),
                y: hi.y.max(b.y),
            };
        }
        let side = (i64::from(hi.x) - i64::from(lo.x)).max(i64::from(hi.y) - i64::from(lo.y)) + 1;
        self.lo = lo;
        let k = (n.isqrt() as i64 + 1).min(1024);
        self.size = (side + k - 1) / k;
        self.nx = self.axis(hi.x, lo.x) + 1;
        let cells = self.nx * (self.axis(hi.y, lo.y) + 1);
        self.place(cells, n, bounds);
    }

    fn place(&mut self, cells: usize, n: usize, bounds: impl Fn(usize) -> (GridXY, GridXY)) {
        self.start.clear();
        self.start.resize(cells + 1, 0);
        for i in 0..n {
            for c in self.cover(bounds(i)) {
                self.start[c + 1] += 1;
            }
        }
        for c in 1..self.start.len() {
            self.start[c] += self.start[c - 1];
        }
        self.fill.clear();
        self.fill.extend_from_slice(&self.start);
        self.items.clear();
        self.items.resize(self.start[cells] as usize, 0);
        for i in 0..n {
            for c in self.cover(bounds(i)) {
                self.items[self.fill[c] as usize] = i as u32;
                self.fill[c] += 1;
            }
        }
    }

    pub(super) fn axis(&self, v: i32, lo: i32) -> usize {
        ((i64::from(v) - i64::from(lo)) / self.size) as usize
    }

    pub(super) fn cell(&self, x: i32, y: i32) -> usize {
        self.axis(y, self.lo.y) * self.nx + self.axis(x, self.lo.x)
    }

    pub(super) fn cover(&self, (a, b): (GridXY, GridXY)) -> impl Iterator<Item = usize> + use<> {
        let (x0, x1) = (self.axis(a.x, self.lo.x), self.axis(b.x, self.lo.x));
        let (y0, y1) = (self.axis(a.y, self.lo.y), self.axis(b.y, self.lo.y));
        let nx = self.nx;
        (y0..=y1).flat_map(move |y| (x0..=x1).map(move |x| y * nx + x))
    }

    pub(super) fn items(&self, cell: usize) -> &[u32] {
        &self.items[self.start[cell] as usize..self.start[cell + 1] as usize]
    }
}
