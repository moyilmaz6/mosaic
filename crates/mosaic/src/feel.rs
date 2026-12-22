use crate::camera::MAX_TILT;

const NEAR: f64 = 1e-3;
const SPRING_MOST: f64 = 10.0;
const SPRING_STEP: f64 = 1.0 / 240.0;
const NEWTON: u32 = 8;
const HALVINGS: u32 = 40;

// The most stops `max_tilt` holds.
pub const TILT_STOPS: usize = 8;

// A cubic Bezier from (0, 0) to (1, 1), or a spring of mass 1 that takes its own time and ignores a duration.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Curve {
    Bezier { x1: f64, y1: f64, x2: f64, y2: f64 },
    Spring { stiffness: f64, damping: f64 },
}

impl Curve {
    // Smoothstep, exactly.
    pub const SMOOTH: Curve = Curve::Bezier {
        x1: 1.0 / 3.0,
        y1: 0.0,
        x2: 2.0 / 3.0,
        y2: 1.0,
    };

    // Five numbers: 0 and x1, y1, x2, y2; or 1 and stiffness, damping, 0, 0.
    pub fn from_numbers(n: [f64; 5]) -> Option<Curve> {
        let curve = match n[0] {
            0.0 => Curve::Bezier {
                x1: n[1],
                y1: n[2],
                x2: n[3],
                y2: n[4],
            },
            1.0 => Curve::Spring {
                stiffness: n[1],
                damping: n[2],
            },
            _ => return None,
        };
        curve.is_valid().then_some(curve)
    }

    pub fn numbers(self) -> [f64; 5] {
        match self {
            Curve::Bezier { x1, y1, x2, y2 } => [0.0, x1, y1, x2, y2],
            Curve::Spring { stiffness, damping } => [1.0, stiffness, damping, 0.0, 0.0],
        }
    }

    pub fn is_valid(self) -> bool {
        match self {
            Curve::Bezier { x1, y1, x2, y2 } => {
                (0.0..=1.0).contains(&x1)
                    && (0.0..=1.0).contains(&x2)
                    && y1.is_finite()
                    && y2.is_finite()
            }
            Curve::Spring { stiffness, damping } => {
                stiffness.is_finite() && damping.is_finite() && stiffness > 0.0 && damping > 0.0
            }
        }
    }
}

// A curve ready to run: a spring's own time is found once.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ease {
    curve: Curve,
    settle: f64,
}

impl Ease {
    pub fn new(curve: Curve) -> Ease {
        Ease {
            curve,
            settle: settle(curve, 0.0),
        }
    }

    pub fn curve(&self) -> Curve {
        self.curve
    }

    // The time a change takes: `given` for a Bezier, the spring's own time for a spring; 0 is no change in time for both.
    pub fn time(&self, given: f64) -> f64 {
        self.time_from(given, 0.0)
    }

    // As `time`, for a spring that starts with `velocity` in progress per second.
    pub fn time_from(&self, given: f64, velocity: f64) -> f64 {
        match self.curve {
            _ if given.is_nan() || given <= 0.0 => 0.0,
            Curve::Bezier { .. } => given,
            Curve::Spring { .. } if velocity == 0.0 => self.settle,
            curve @ Curve::Spring { .. } => settle(curve, velocity),
        }
    }

    // Progress `elapsed` seconds into a change `time` long, 1 at its end; a spring may pass 1 on the way.
    pub fn progress(&self, elapsed: f64, time: f64, velocity: f64) -> f64 {
        if elapsed >= time || time <= 0.0 {
            return 1.0;
        }
        let elapsed = elapsed.max(0.0);
        match self.curve {
            Curve::Bezier { x1, y1, x2, y2 } => bezier([x1, y1, x2, y2], elapsed / time),
            curve @ Curve::Spring { .. } => 1.0 - spring(curve, velocity, elapsed),
        }
    }

    // Progress at a fraction `t` of the change's time, 0 before it and 1 after it.
    pub fn at(&self, t: f64) -> f64 {
        match t {
            t if t <= 0.0 => 0.0,
            t if t >= 1.0 => 1.0,
            t => {
                let time = self.time(1.0);
                self.progress(t * time, time, 0.0)
            }
        }
    }
}

impl Default for Ease {
    fn default() -> Ease {
        Ease::new(Curve::SMOOTH)
    }
}

fn bezier([x1, y1, x2, y2]: [f64; 4], x: f64) -> f64 {
    let along = |a: f64, b: f64, t: f64| {
        let u = 1.0 - t;
        3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
    };
    let slope = |a: f64, b: f64, t: f64| {
        let u = 1.0 - t;
        3.0 * u * u * a + 6.0 * u * t * (b - a) + 3.0 * t * t * (1.0 - b)
    };
    let mut t = x;
    for _ in 0..NEWTON {
        let (off, d) = (along(x1, x2, t) - x, slope(x1, x2, t));
        if off.abs() < 1e-9 {
            return along(y1, y2, t);
        }
        if d.abs() < 1e-9 {
            break;
        }
        t = (t - off / d).clamp(0.0, 1.0);
    }
    let (mut lo, mut hi) = (0.0, 1.0);
    t = x;
    for _ in 0..HALVINGS {
        if along(x1, x2, t) < x {
            lo = t;
        } else {
            hi = t;
        }
        t = (lo + hi) / 2.0;
    }
    along(y1, y2, t)
}

// How far a spring from 0 to 1 still is from 1 after `t` seconds, starting at `velocity`.
fn spring(curve: Curve, velocity: f64, t: f64) -> f64 {
    let Curve::Spring { stiffness, damping } = curve else {
        return 0.0;
    };
    let omega = stiffness.sqrt();
    let zeta = damping / (2.0 * omega);
    if zeta < 1.0 {
        let wd = omega * (1.0 - zeta * zeta).sqrt();
        let b = (zeta * omega - velocity) / wd;
        (-zeta * omega * t).exp() * ((wd * t).cos() + b * (wd * t).sin())
    } else if zeta == 1.0 {
        (1.0 + (omega - velocity) * t) * (-omega * t).exp()
    } else {
        let root = (zeta * zeta - 1.0).sqrt();
        let (r1, r2) = (-omega * (zeta - root), -omega * (zeta + root));
        let c2 = (-velocity - r1) / (r2 - r1);
        (1.0 - c2) * (r1 * t).exp() + c2 * (r2 * t).exp()
    }
}

fn settle(curve: Curve, velocity: f64) -> f64 {
    let Curve::Spring { stiffness, .. } = curve else {
        return 0.0;
    };
    let rate = stiffness.sqrt().max(1.0);
    let mut t = 0.0;
    while t < SPRING_MOST {
        let off = spring(curve, velocity, t);
        let speed = (spring(curve, velocity, t + SPRING_STEP) - off) / SPRING_STEP;
        if off.abs() < NEAR && speed.abs() < NEAR * rate {
            return t;
        }
        t += SPRING_STEP;
    }
    SPRING_MOST
}

// The most tilt at a zoom; between stops it runs straight, and past the ends it holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TiltStop {
    pub zoom: f64,
    pub degrees: f64,
}

// Up to `TILT_STOPS` stops, by zoom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tilts {
    stops: [TiltStop; TILT_STOPS],
    len: usize,
}

impl Tilts {
    // The first `TILT_STOPS` of `stops`.
    pub fn of(stops: &[TiltStop]) -> Tilts {
        let mut out = Tilts {
            stops: [TiltStop {
                zoom: 0.0,
                degrees: 0.0,
            }; TILT_STOPS],
            len: stops.len().min(TILT_STOPS),
        };
        out.stops[..out.len].copy_from_slice(&stops[..out.len]);
        out
    }

    pub fn at(&self, zoom: f64) -> f64 {
        at_zoom(&self.stops[..self.len], zoom, |s| [s.zoom, s.degrees]).unwrap_or(0.0)
    }
}

// The value at a zoom of stops rising in zoom, read as zoom and value: straight between them, held past the ends; `None` for no stops.
pub(crate) fn at_zoom<S>(stops: &[S], zoom: f64, read: impl Fn(&S) -> [f64; 2]) -> Option<f64> {
    let (first, last) = (read(stops.first()?), read(stops.last()?));
    if zoom <= first[0] {
        return Some(first[1]);
    }
    for pair in stops.windows(2) {
        let (a, b) = (read(&pair[0]), read(&pair[1]));
        if zoom < b[0] {
            let t = (zoom - a[0]) / (b[0] - a[0]);
            return Some(a[1] + (b[1] - a[1]) * t);
        }
    }
    Some(last[1])
}

impl Default for Tilts {
    fn default() -> Tilts {
        Tilts::of(&Feel::default().max_tilt)
    }
}

// Every gesture, inertia, camera-move and transition value, set whole; points, seconds, degrees and zoom levels.
#[derive(Clone, Debug, PartialEq)]
pub struct Feel {
    pub tap_time: f64,
    pub tap_slop: f64,
    pub double_tap_time: f64,
    pub double_tap_reach: f64,
    pub double_tap_zoom: f64,
    pub double_tap_zoom_time: f64,
    pub tap_target: f64,
    pub pan_deceleration: f64,
    pub fling_from: f64,
    pub fling_to: f64,
    pub fling_window: f64,
    pub tilt_slop: f64,
    pub tilt_wait: f64,
    pub tilt_rate: f64,
    pub turn_slop: f64,
    pub max_tilt: Vec<TiltStop>,
    pub wheel_zoom_rate: f64,
    pub trackpad_zoom_rate: f64,
    pub fly_speed: f64,
    pub fly_curvature: f64,
    pub longest_move: f64,
    pub move_curve: Curve,
    pub label_fade: f64,
    pub bubble_slide: f64,
    pub bubble_hysteresis: f64,
    pub marker_glide: f64,
    pub marker_grow: f64,
    pub pin_grow: f64,
    pub glow_fade: f64,
    pub transition_curve: Curve,
    pub pin_curve: Curve,
}

impl Default for Feel {
    fn default() -> Feel {
        Feel {
            tap_time: 0.3,
            tap_slop: 8.0,
            double_tap_time: 0.3,
            double_tap_reach: 24.0,
            double_tap_zoom: 1.0,
            double_tap_zoom_time: 0.25,
            tap_target: 44.0,
            pan_deceleration: 0.998,
            fling_from: 100.0,
            fling_to: 10.0,
            fling_window: 0.05,
            tilt_slop: 8.0,
            tilt_wait: 0.12,
            tilt_rate: 0.3,
            turn_slop: 15.0,
            max_tilt: vec![
                TiltStop {
                    zoom: 4.0,
                    degrees: 0.0,
                },
                TiltStop {
                    zoom: 10.0,
                    degrees: 40.0,
                },
                TiltStop {
                    zoom: 16.0,
                    degrees: 60.0,
                },
            ],
            wheel_zoom_rate: 1.0 / 450.0,
            trackpad_zoom_rate: 1.0 / 100.0,
            fly_speed: 1.2,
            fly_curvature: std::f64::consts::SQRT_2,
            longest_move: 4.0,
            move_curve: Curve::SMOOTH,
            label_fade: 0.25,
            bubble_slide: 0.25,
            bubble_hysteresis: 0.6,
            marker_glide: 1.0,
            marker_grow: 0.0,
            pin_grow: 0.0,
            glow_fade: 0.25,
            transition_curve: Curve::SMOOTH,
            pin_curve: Curve::SMOOTH,
        }
    }
}

impl Feel {
    // The flat order every SDK sends: each number in field order, a curve as its five numbers, `max_tilt` as a count then zoom and degree pairs.
    pub fn from_numbers(numbers: &[f64]) -> Result<Feel, String> {
        let mut r = Reader {
            at: numbers.iter(),
            len: numbers.len(),
        };
        let mut feel = Feel {
            tap_time: r.next()?,
            tap_slop: r.next()?,
            double_tap_time: r.next()?,
            double_tap_reach: r.next()?,
            double_tap_zoom: r.next()?,
            double_tap_zoom_time: r.next()?,
            tap_target: r.next()?,
            pan_deceleration: r.next()?,
            fling_from: r.next()?,
            fling_to: r.next()?,
            fling_window: r.next()?,
            tilt_slop: r.next()?,
            tilt_wait: r.next()?,
            tilt_rate: r.next()?,
            turn_slop: r.next()?,
            ..Feel::default()
        };
        let count = r.next()?;
        if !(count >= 0.0 && count <= TILT_STOPS as f64 && count.fract() == 0.0) {
            return Err(format!(
                "feel: max tilt has {count} stops, not 0 to {TILT_STOPS}"
            ));
        }
        feel.max_tilt = (0..count as usize)
            .map(|_| {
                Ok(TiltStop {
                    zoom: r.next()?,
                    degrees: r.next()?,
                })
            })
            .collect::<Result<_, String>>()?;
        feel.wheel_zoom_rate = r.next()?;
        feel.trackpad_zoom_rate = r.next()?;
        feel.fly_speed = r.next()?;
        feel.fly_curvature = r.next()?;
        feel.longest_move = r.next()?;
        feel.move_curve = r.curve("move curve")?;
        feel.label_fade = r.next()?;
        feel.bubble_slide = r.next()?;
        feel.bubble_hysteresis = r.next()?;
        feel.marker_glide = r.next()?;
        feel.marker_grow = r.next()?;
        feel.pin_grow = r.next()?;
        feel.glow_fade = r.next()?;
        feel.transition_curve = r.curve("transition curve")?;
        feel.pin_curve = r.curve("pin curve")?;
        let extra = r.at.count();
        if extra > 0 {
            return Err(format!("feel: {extra} numbers follow the last"));
        }
        feel.check()?;
        Ok(feel)
    }

    pub fn numbers(&self) -> Vec<f64> {
        let mut out = vec![
            self.tap_time,
            self.tap_slop,
            self.double_tap_time,
            self.double_tap_reach,
            self.double_tap_zoom,
            self.double_tap_zoom_time,
            self.tap_target,
            self.pan_deceleration,
            self.fling_from,
            self.fling_to,
            self.fling_window,
            self.tilt_slop,
            self.tilt_wait,
            self.tilt_rate,
            self.turn_slop,
            self.max_tilt.len() as f64,
        ];
        out.extend(self.max_tilt.iter().flat_map(|s| [s.zoom, s.degrees]));
        out.extend([
            self.wheel_zoom_rate,
            self.trackpad_zoom_rate,
            self.fly_speed,
            self.fly_curvature,
            self.longest_move,
        ]);
        out.extend(self.move_curve.numbers());
        out.extend([
            self.label_fade,
            self.bubble_slide,
            self.bubble_hysteresis,
            self.marker_glide,
            self.marker_grow,
            self.pin_grow,
            self.glow_fade,
        ]);
        out.extend(self.transition_curve.numbers());
        out.extend(self.pin_curve.numbers());
        out
    }

    // Every number finite and in its range, the stops rising in zoom within 0 to 60 degrees, the curves valid.
    pub fn check(&self) -> Result<(), String> {
        let unit = |v: f64| v > 0.0 && v < 1.0;
        let ranged = [
            ("tap time", self.tap_time, self.tap_time >= 0.0),
            ("tap slop", self.tap_slop, self.tap_slop >= 0.0),
            (
                "double tap time",
                self.double_tap_time,
                self.double_tap_time >= 0.0,
            ),
            (
                "double tap reach",
                self.double_tap_reach,
                self.double_tap_reach >= 0.0,
            ),
            (
                "double tap zoom",
                self.double_tap_zoom,
                self.double_tap_zoom >= 0.0,
            ),
            (
                "double tap zoom time",
                self.double_tap_zoom_time,
                self.double_tap_zoom_time >= 0.0,
            ),
            ("tap target", self.tap_target, self.tap_target >= 0.0),
            (
                "pan deceleration",
                self.pan_deceleration,
                unit(self.pan_deceleration),
            ),
            (
                "fling from",
                self.fling_from,
                self.fling_from >= self.fling_to,
            ),
            ("fling to", self.fling_to, self.fling_to > 0.0),
            ("fling window", self.fling_window, self.fling_window > 0.0),
            ("tilt slop", self.tilt_slop, self.tilt_slop >= 0.0),
            ("tilt wait", self.tilt_wait, self.tilt_wait >= 0.0),
            ("tilt rate", self.tilt_rate, self.tilt_rate >= 0.0),
            (
                "turn slop",
                self.turn_slop,
                (0.0..=180.0).contains(&self.turn_slop),
            ),
            (
                "wheel zoom rate",
                self.wheel_zoom_rate,
                self.wheel_zoom_rate >= 0.0,
            ),
            (
                "trackpad zoom rate",
                self.trackpad_zoom_rate,
                self.trackpad_zoom_rate >= 0.0,
            ),
            ("fly speed", self.fly_speed, self.fly_speed > 0.0),
            (
                "fly curvature",
                self.fly_curvature,
                self.fly_curvature > 0.0,
            ),
            ("longest move", self.longest_move, self.longest_move >= 0.0),
            ("label fade", self.label_fade, self.label_fade >= 0.0),
            ("bubble slide", self.bubble_slide, self.bubble_slide >= 0.0),
            (
                "bubble hysteresis",
                self.bubble_hysteresis,
                (0.0..=1.0).contains(&self.bubble_hysteresis),
            ),
            ("marker glide", self.marker_glide, self.marker_glide >= 0.0),
            ("marker grow", self.marker_grow, self.marker_grow >= 0.0),
            ("pin grow", self.pin_grow, self.pin_grow >= 0.0),
            ("glow fade", self.glow_fade, self.glow_fade >= 0.0),
        ];
        if let Some((name, v, _)) = ranged.iter().find(|(_, v, ok)| !v.is_finite() || !ok) {
            return Err(format!("feel: {name} {v} is out of its range"));
        }
        if self.max_tilt.len() > TILT_STOPS {
            return Err(format!(
                "feel: max tilt has {} stops, more than {TILT_STOPS}",
                self.max_tilt.len()
            ));
        }
        let stop = |s: &TiltStop| s.zoom.is_finite() && (0.0..=MAX_TILT).contains(&s.degrees);
        let rising = self.max_tilt.windows(2).all(|w| w[0].zoom < w[1].zoom);
        if !(self.max_tilt.iter().all(stop) && rising) {
            return Err(format!(
                "feel: max tilt {:?} is not stops rising in zoom within 0 to {MAX_TILT} degrees",
                self.max_tilt
            ));
        }
        for (name, curve) in [
            ("move curve", self.move_curve),
            ("transition curve", self.transition_curve),
            ("pin curve", self.pin_curve),
        ] {
            if !curve.is_valid() {
                return Err(format!("feel: {name} {curve:?} is not a curve"));
            }
        }
        Ok(())
    }
}

struct Reader<'a> {
    at: std::slice::Iter<'a, f64>,
    len: usize,
}

impl Reader<'_> {
    fn next(&mut self) -> Result<f64, String> {
        self.at
            .next()
            .copied()
            .ok_or_else(|| format!("feel: {} numbers are too few", self.len))
    }

    fn curve(&mut self, name: &str) -> Result<Curve, String> {
        let n = [
            self.next()?,
            self.next()?,
            self.next()?,
            self.next()?,
            self.next()?,
        ];
        Curve::from_numbers(n).ok_or_else(|| format!("feel: {name} {n:?} is not a curve"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Every SDK sends the feel as this flat list, so its order and length are a contract with all three.
    #[test]
    fn the_flat_numbers_read_back_and_one_short_is_refused() {
        let numbers = Feel::default().numbers();
        assert_eq!(Feel::from_numbers(&numbers), Ok(Feel::default()));
        assert!(Feel::from_numbers(&numbers[..numbers.len() - 1]).is_err());
    }
}
