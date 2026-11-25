use kiln_core::GridXY;

const MAX_BANDS: usize = 1024;

// An x-sweep over closed boxes in y-bands of equal height, each band listing the boxes it meets that
// still reach the sweep line. Boxes are added by non-decreasing lo.x; a stab's x is above every lo.x
// added before it and not above any added after it.
#[derive(Default)]
pub(crate) struct Sweep {
    y0: i64,
    height: i64,
    used: usize,
    bands: Vec<Vec<Act>>,
}

#[derive(Clone, Copy)]
struct Act {
    x1: i32,
    y0: i32,
    y1: i32,
    i: u32,
}

impl Sweep {
    // For about n boxes within y0..=y1.
    pub(crate) fn reset(&mut self, n: usize, y0: i32, y1: i32) {
        let bands = (n.isqrt() + 1).min(MAX_BANDS) as u64;
        let span = (i64::from(y1) - i64::from(y0) + 1).max(1) as u64;
        let height = span.div_ceil(bands);
        self.y0 = i64::from(y0);
        self.height = height as i64;
        self.used = span.div_ceil(height) as usize;
        if self.bands.len() < self.used {
            self.bands.resize_with(self.used, Vec::new);
        }
        self.bands[..self.used].iter_mut().for_each(Vec::clear);
    }

    fn band(&self, y: i32) -> usize {
        (((i64::from(y) - self.y0).max(0) / self.height) as usize).min(self.used - 1)
    }

    fn start(&self, b: usize) -> i64 {
        self.y0 + b as i64 * self.height
    }

    // Calls `f(j)` once for every box added before that meets [lo, hi], then adds box i.
    pub(crate) fn add(&mut self, i: u32, lo: GridXY, hi: GridXY, mut f: impl FnMut(u32)) {
        let (b0, b1) = (self.band(lo.y), self.band(hi.y));
        for b in b0..=b1 {
            // A pair is reported in the band of the higher of its two lo.y.
            let floor = if b == b0 { i64::MIN } else { self.start(b) };
            let list = &mut self.bands[b];
            let mut k = 0;
            while k < list.len() {
                let a = list[k];
                if a.x1 < lo.x {
                    list.swap_remove(k);
                    continue;
                }
                if a.y0 <= hi.y && lo.y <= a.y1 && i64::from(a.y0) >= floor {
                    f(a.i);
                }
                k += 1;
            }
            list.push(Act {
                x1: hi.x,
                y0: lo.y,
                y1: hi.y,
                i,
            });
        }
    }

    // Calls `f(j)` once for every added box with x <= hi.x and lo.y <= y.
    pub(crate) fn stab(&mut self, x: i32, y: i32, mut f: impl FnMut(u32)) {
        if i64::from(y) < self.y0 {
            return;
        }
        for b in 0..=self.band(y) {
            // A box is reported in the band of its lo.y.
            let floor = if b == 0 { i64::MIN } else { self.start(b) };
            let list = &mut self.bands[b];
            let mut k = 0;
            while k < list.len() {
                let a = list[k];
                if a.x1 < x {
                    list.swap_remove(k);
                    continue;
                }
                if a.y0 <= y && i64::from(a.y0) >= floor {
                    f(a.i);
                }
                k += 1;
            }
        }
    }
}
