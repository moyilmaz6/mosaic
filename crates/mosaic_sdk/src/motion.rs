use std::f64::consts::{LN_2, SQRT_2, TAU};

use mosaic::{Camera, Map, smoothstep};

const TILE: f64 = 512.0;
const RHO: f64 = SQRT_2;
const FLY_SPEED: f64 = 1.2;
const FLY_MOST: f64 = 4.0;
const ZOOM_TIME: f64 = 0.25;
const FRICTION: f64 = 0.998;
const FLING_START: f64 = 100.0;
const FLING_END: f64 = 10.0;

pub(crate) enum Motion {
    Fly(Fly),
    Fling(Fling),
    Zoom(Zoom),
}

impl Motion {
    pub(crate) fn step(&mut self, map: &mut Map, now: f64) -> bool {
        match self {
            Motion::Fly(fly) => fly.step(map, now),
            Motion::Fling(fling) => fling.step(map, now),
            Motion::Zoom(zoom) => zoom.step(map, now),
        }
    }
}

pub(crate) struct Fly {
    from: Camera,
    to: Camera,
    origin: [f64; 3],
    toward: [f64; 3],
    turn: f64,
    path: Path,
    length: f64,
    start: Option<f64>,
}

enum Path {
    Curve { w0: f64, r0: f64 },
    Zoom { u1: f64, rate: f64 },
}

impl Fly {
    pub(crate) fn new(from: Camera, to: Camera, span: f64) -> Fly {
        let to = to.normalised();
        let origin = unit(from.lon, from.lat);
        let target = unit(to.lon, to.lat);
        let cos = dot(origin, target).clamp(-1.0, 1.0);
        let side = sub(target, scaled(origin, cos));
        let sin = dot(side, side).sqrt();
        let u1 = sin.atan2(cos);
        let toward = if sin > 0.0 {
            scaled(side, 1.0 / sin)
        } else {
            let lon = from.lon.to_radians();
            [-lon.sin(), lon.cos(), 0.0]
        };
        let w0 = span * TAU / (TILE * from.zoom.exp2());
        let w1 = w0 * (from.zoom - to.zoom).exp2();
        let rho2 = RHO * RHO;
        let b = |w: f64, sign: f64| {
            (w1 * w1 - w0 * w0 + sign * rho2 * rho2 * u1 * u1) / (2.0 * w * rho2 * u1)
        };
        let (r0, r1) = (-b(w0, 1.0).asinh(), -b(w1, -1.0).asinh());
        let curve = (r1 - r0) / RHO;
        let (path, length) = if u1 > 1e-9 * w0.min(w1) && curve.is_finite() {
            (Path::Curve { w0, r0 }, curve)
        } else {
            let rate = if w1 < w0 { -RHO } else { RHO };
            (Path::Zoom { u1, rate }, (w1 / w0).ln().abs() / RHO)
        };
        Fly {
            from,
            to,
            origin,
            toward,
            turn: (to.bearing - from.bearing + 180.0).rem_euclid(360.0) - 180.0,
            path,
            length,
            start: None,
        }
    }

    fn step(&mut self, map: &mut Map, now: f64) -> bool {
        let start = *self.start.get_or_insert(now);
        let t = match self.length > 0.0 {
            true => (now - start).max(0.0) / (self.length / FLY_SPEED).min(FLY_MOST),
            false => 1.0,
        };
        if t >= 1.0 {
            map.set_camera(self.to);
            return false;
        }
        let k = smoothstep(t);
        let s = k * self.length;
        let (zoom, angle) = match self.path {
            Path::Curve { w0, r0 } => {
                let w = w0 * r0.cosh() / (RHO * s + r0).cosh();
                let u = w0 * (r0.cosh() * (RHO * s + r0).tanh() - r0.sinh()) / (RHO * RHO);
                ((w0 / w).log2(), u)
            }
            Path::Zoom { u1, rate } => (-rate * s / LN_2, u1 * k),
        };
        let p = add(
            scaled(self.origin, angle.cos()),
            scaled(self.toward, angle.sin()),
        );
        map.set_camera(Camera {
            lon: p[1].atan2(p[0]).to_degrees(),
            lat: p[2].clamp(-1.0, 1.0).asin().to_degrees(),
            zoom: self.from.zoom + zoom,
            bearing: self.from.bearing + self.turn * k,
            tilt: self.from.tilt + (self.to.tilt - self.from.tilt) * k,
        });
        true
    }
}

pub(crate) struct Fling {
    at: [f64; 2],
    velocity: [f64; 2],
    start: f64,
    end: f64,
    moved: [f64; 2],
}

impl Fling {
    pub(crate) fn new(at: [f64; 2], velocity: [f64; 2], now: f64, scale: f64) -> Option<Fling> {
        let speed = velocity[0].hypot(velocity[1]) / scale;
        (speed >= FLING_START).then(|| Fling {
            at,
            velocity,
            start: now,
            end: (speed / FLING_END).ln() / decay(),
            moved: [0.0; 2],
        })
    }

    fn step(&mut self, map: &mut Map, now: f64) -> bool {
        let t = (now - self.start).clamp(0.0, self.end);
        let gone = (1.0 - (-decay() * t).exp()) / decay();
        let d = self.velocity.map(|v| v * gone);
        let to = [
            self.at[0] + d[0] - self.moved[0],
            self.at[1] + d[1] - self.moved[1],
        ];
        map.set_camera(map.view().pan(self.at, to));
        self.moved = d;
        t < self.end
    }
}

pub(crate) struct Zoom {
    from: Camera,
    at: [f64; 2],
    start: f64,
}

impl Zoom {
    pub(crate) fn new(from: Camera, at: [f64; 2], now: f64) -> Zoom {
        Zoom {
            from,
            at,
            start: now,
        }
    }

    fn step(&mut self, map: &mut Map, now: f64) -> bool {
        let t = ((now - self.start) / ZOOM_TIME).clamp(0.0, 1.0);
        map.set_camera(self.from);
        map.set_camera(map.view().zoom_about(self.at, smoothstep(t)));
        t < 1.0
    }
}

fn decay() -> f64 {
    -1000.0 * FRICTION.ln()
}

fn unit(lon: f64, lat: f64) -> [f64; 3] {
    let (lon, lat) = (lon.to_radians(), lat.to_radians());
    [lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin()]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scaled(a: [f64; 3], by: f64) -> [f64; 3] {
    a.map(|v| v * by)
}
