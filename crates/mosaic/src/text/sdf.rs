use skrifa::{DrawMemory, GlyphId, PathSink, ScalerFont};

pub(crate) const PPEM: f32 = 48.0;
pub(crate) const SPREAD: f32 = 8.0;
const TOLERANCE: f32 = 0.1;
const LARGEST: u32 = 1024;

pub(crate) struct Field {
    pub width: u32,
    pub height: u32,
    pub left: f32,
    pub top: f32,
    pub pixels: Vec<u8>,
}

pub(crate) fn field(scaler: &ScalerFont, glyph: u32) -> (Option<Field>, u64) {
    let mut path = Flatten::default();
    let drawn = scaler
        .outline(GlyphId::new(glyph))
        .is_some_and(|outline| outline.draw(DrawMemory::Scratch, &mut path).is_ok());
    path.close();
    if !drawn || path.segments.is_empty() {
        return (None, 0);
    }
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for s in &path.segments {
        for p in [[s[0], s[1]], [s[2], s[3]]] {
            for k in 0..2 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
    }
    let left = lo[0].floor() - SPREAD;
    let top = hi[1].ceil() + SPREAD;
    let width = (hi[0].ceil() + SPREAD - left) as u32;
    let height = (top - (lo[1].floor() - SPREAD)) as u32;
    if width > LARGEST || height > LARGEST {
        return (None, 0);
    }
    let segments: Vec<[f32; 4]> = path
        .segments
        .iter()
        .map(|s| [s[0] - left, top - s[1], s[2] - left, top - s[3]])
        .collect();
    let (w, h) = (width as usize, height as usize);
    let mut near = vec![SPREAD; w * h];
    let mut work = 0u64;
    for &[ax, ay, bx, by] in &segments {
        let x0 = ((ax.min(bx) - SPREAD).floor().max(0.0)) as usize;
        let x1 = ((ax.max(bx) + SPREAD).ceil() as usize).min(w);
        let y0 = ((ay.min(by) - SPREAD).floor().max(0.0)) as usize;
        let y1 = ((ay.max(by) + SPREAD).ceil() as usize).min(h);
        let (dx, dy) = (bx - ax, by - ay);
        let len2 = (dx * dx + dy * dy).max(1e-12);
        for j in y0..y1 {
            let py = j as f32 + 0.5 - ay;
            let row = &mut near[j * w..(j + 1) * w];
            for (i, d) in row.iter_mut().enumerate().take(x1).skip(x0) {
                let px = i as f32 + 0.5 - ax;
                let t = ((px * dx + py * dy) / len2).clamp(0.0, 1.0);
                let (ex, ey) = (px - t * dx, py - t * dy);
                *d = d.min((ex * ex + ey * ey).sqrt());
            }
        }
        work += ((x1.saturating_sub(x0)) * (y1.saturating_sub(y0))) as u64;
    }
    let mut pixels = vec![0u8; w * h];
    let mut crossings: Vec<(f32, i32)> = Vec::new();
    for j in 0..h {
        let y = j as f32 + 0.5;
        crossings.clear();
        for &[ax, ay, bx, by] in &segments {
            if (ay <= y) != (by <= y) {
                let x = ax + (y - ay) * (bx - ax) / (by - ay);
                crossings.push((x, if by > ay { 1 } else { -1 }));
            }
        }
        crossings.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (mut winding, mut next) = (0, 0);
        for i in 0..w {
            let x = i as f32 + 0.5;
            while next < crossings.len() && crossings[next].0 < x {
                winding += crossings[next].1;
                next += 1;
            }
            let d = near[j * w + i];
            let signed = if winding != 0 { d } else { -d };
            let v = (0.5 + signed / (2.0 * SPREAD)).clamp(0.0, 1.0);
            pixels[j * w + i] = (v * 255.0).round() as u8;
        }
        work += segments.len() as u64;
    }
    let field = Field {
        width,
        height,
        left,
        top,
        pixels,
    };
    (Some(field), work)
}

#[derive(Default)]
struct Flatten {
    segments: Vec<[f32; 4]>,
    start: [f32; 2],
    at: [f32; 2],
}

impl Flatten {
    fn segment(&mut self, to: [f32; 2]) {
        if to != self.at {
            self.segments.push([self.at[0], self.at[1], to[0], to[1]]);
        }
        self.at = to;
    }

    fn pieces(deviation: f32) -> u32 {
        ((deviation / TOLERANCE).sqrt().ceil() as u32).clamp(1, 64)
    }
}

impl PathSink for Flatten {
    fn move_to(&mut self, x: f32, y: f32) {
        self.close();
        self.start = [x, y];
        self.at = [x, y];
    }

    fn line_to(&mut self, x: f32, y: f32) {
        self.segment([x, y]);
    }

    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        let [ax, ay] = self.at;
        let deviation = 0.25 * (ax - 2.0 * cx0 + x).hypot(ay - 2.0 * cy0 + y);
        let n = Self::pieces(deviation);
        for k in 1..=n {
            let t = k as f32 / n as f32;
            let u = 1.0 - t;
            self.segment([
                u * u * ax + 2.0 * u * t * cx0 + t * t * x,
                u * u * ay + 2.0 * u * t * cy0 + t * t * y,
            ]);
        }
    }

    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        let [ax, ay] = self.at;
        let d0 = (ax - 2.0 * cx0 + cx1).hypot(ay - 2.0 * cy0 + cy1);
        let d1 = (cx0 - 2.0 * cx1 + x).hypot(cy0 - 2.0 * cy1 + y);
        let n = Self::pieces(0.75 * d0.max(d1));
        for k in 1..=n {
            let t = k as f32 / n as f32;
            let u = 1.0 - t;
            let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            self.segment([
                a * ax + b * cx0 + c * cx1 + d * x,
                a * ay + b * cy0 + c * cy1 + d * y,
            ]);
        }
    }

    fn close(&mut self) {
        let start = self.start;
        self.segment(start);
    }
}
