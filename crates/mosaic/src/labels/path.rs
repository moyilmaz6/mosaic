use std::f64::consts::{PI, TAU};

use crate::text::ShapedLine;

const BEND: f64 = PI / 6.0;

// A glyph laid on a path: its centre on screen in device pixels, and the path's direction there, in radians from the screen's x axis with y down.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Laid {
    pub at: [f64; 2],
    pub angle: f64,
}

struct Polyline {
    points: Vec<[f64; 2]>,
    along: Vec<f64>,
}

impl Polyline {
    fn new(points: Vec<[f64; 2]>) -> Polyline {
        let mut along = Vec::with_capacity(points.len());
        let mut total = 0.0;
        for (i, p) in points.iter().enumerate() {
            if let Some(q) = i.checked_sub(1).map(|j| points[j]) {
                total += (p[0] - q[0]).hypot(p[1] - q[1]);
            }
            along.push(total);
        }
        Polyline { points, along }
    }

    fn length(&self) -> f64 {
        self.along.last().copied().unwrap_or(0.0)
    }

    fn reverse(&mut self) {
        let length = self.length();
        self.points.reverse();
        self.along.reverse();
        self.along.iter_mut().for_each(|a| *a = length - *a);
    }

    // The point `s` along, carried on straight past either end.
    fn at(&self, s: f64) -> [f64; 2] {
        let n = self.points.len();
        let i = self.along.partition_point(|&a| a <= s).clamp(1, n - 1);
        let (a0, a1) = (self.along[i - 1], self.along[i]);
        let t = if a1 > a0 { (s - a0) / (a1 - a0) } else { 0.0 };
        let (p, q) = (self.points[i - 1], self.points[i]);
        [p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]
    }
}

// Lays a line of glyphs along a projected path, centred at its point `anchor` and read left to right; when `strict`, `None` if the text runs off the path or two neighbouring glyphs turn by more than 30°.
pub(crate) fn lay(
    points: &[[f64; 2]],
    anchor: usize,
    line: &ShapedLine,
    px: f64,
    strict: bool,
) -> Option<Vec<Laid>> {
    if points.len() < 2 || anchor >= points.len() {
        return None;
    }
    let mut path = Polyline::new(points.to_vec());
    let mut mid = path.along[anchor];
    let half = f64::from(line.width) * px / 2.0;
    if strict && (mid < half || mid + half > path.length()) {
        return None;
    }
    if path.at(mid + half)[0] < path.at(mid - half)[0] {
        path.reverse();
        mid = path.length() - mid;
    }
    let start = mid - half;
    let mut out = Vec::with_capacity(line.glyphs.len());
    let mut last: Option<f64> = None;
    for g in &line.glyphs {
        let advance = f64::from(g.advance) * px;
        let s = start + f64::from(g.x) * px + advance / 2.0;
        let h = (advance / 2.0).max(1.0);
        let (p, q) = (path.at(s - h), path.at(s + h));
        let angle = (q[1] - p[1]).atan2(q[0] - p[0]);
        if advance > 0.0 {
            if strict && last.is_some_and(|l| turn(angle - l).abs() > BEND) {
                return None;
            }
            last = Some(angle);
        }
        out.push(Laid {
            at: path.at(s),
            angle,
        });
    }
    Some(out)
}

fn turn(by: f64) -> f64 {
    (by + PI).rem_euclid(TAU) - PI
}
