use std::f64::consts::{LN_2, TAU};

use mosaic::{Camera, Ease, Feel, Map};

const TILE: f64 = 512.0;
const PROBE: f64 = 1e-4;
const LEVEL_POINTS: f64 = 256.0;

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
    rho: f64,
    length: f64,
    ease: Ease,
    given: f64,
    velocity: f64,
    time: f64,
    start: Option<f64>,
}

enum Path {
    Curve { w0: f64, r0: f64 },
    Zoom { u1: f64, rate: f64 },
}

impl Fly {
    // `duration` in seconds, at most the feel's longest move; `None` takes a time from the path's length; a spring takes its own.
    pub(crate) fn new(
        from: Camera,
        to: Camera,
        span: f64,
        duration: Option<f64>,
        feel: &Feel,
        ease: Ease,
    ) -> Fly {
        let rho = feel.fly_curvature;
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
        let rho2 = rho * rho;
        let b = |w: f64, sign: f64| {
            (w1 * w1 - w0 * w0 + sign * rho2 * rho2 * u1 * u1) / (2.0 * w * rho2 * u1)
        };
        let (r0, r1) = (-b(w0, 1.0).asinh(), -b(w1, -1.0).asinh());
        let curve = (r1 - r0) / rho;
        let (path, length) = if u1 > 1e-9 * w0.min(w1) && curve.is_finite() {
            (Path::Curve { w0, r0 }, curve)
        } else {
            let rate = if w1 < w0 { -rho } else { rho };
            (Path::Zoom { u1, rate }, (w1 / w0).ln().abs() / rho)
        };
        let given = duration
            .unwrap_or(length / feel.fly_speed)
            .min(feel.longest_move);
        Fly {
            from,
            to,
            origin,
            toward,
            turn: (to.bearing - from.bearing + 180.0).rem_euclid(360.0) - 180.0,
            path,
            rho,
            length,
            ease,
            given,
            velocity: 0.0,
            time: ease.time(given),
            start: None,
        }
    }

    // A spring move keeps `velocity`, the camera's as `moved` measures it per second, along its own path; a Bezier move starts still.
    pub(crate) fn keeping(mut self, velocity: Option<[f64; 3]>) -> Fly {
        let (Some(v), mosaic::Curve::Spring { .. }) = (velocity, self.ease.curve()) else {
            return self;
        };
        if self.time <= 0.0 {
            return self;
        }
        let d = moved(self.camera_at(0.0), self.camera_at(PROBE)).map(|d| d / PROBE);
        let along = dot(d, d);
        if along > 0.0 {
            self.velocity = dot(v, d) / along;
            self.time = self.ease.time_from(self.given, self.velocity);
        }
        self
    }

    fn step(&mut self, map: &mut Map, now: f64) -> bool {
        let start = *self.start.get_or_insert(now);
        if now - start >= self.time {
            map.set_camera(self.to);
            return false;
        }
        let k = self.ease.progress(now - start, self.time, self.velocity);
        map.set_camera(self.camera_at(k));
        true
    }

    fn camera_at(&self, k: f64) -> Camera {
        let rho = self.rho;
        let s = k * self.length;
        let (zoom, angle) = match self.path {
            Path::Curve { w0, r0 } => {
                let w = w0 * r0.cosh() / (rho * s + r0).cosh();
                let u = w0 * (r0.cosh() * (rho * s + r0).tanh() - r0.sinh()) / (rho * rho);
                ((w0 / w).log2(), u)
            }
            Path::Zoom { u1, rate } => (-rate * s / LN_2, u1 * k),
        };
        let p = add(
            scaled(self.origin, angle.cos()),
            scaled(self.toward, angle.sin()),
        );
        Camera {
            lon: p[1].atan2(p[0]).to_degrees(),
            lat: p[2].clamp(-1.0, 1.0).asin().to_degrees(),
            zoom: self.from.zoom + zoom,
            bearing: self.from.bearing + self.turn * k,
            tilt: self.from.tilt + (self.to.tilt - self.from.tilt) * k,
        }
    }
}

// The change from `a` to `b`: points east and north at `a`'s zoom, and zoom levels counted as points.
pub(crate) fn moved(a: Camera, b: Camera) -> [f64; 3] {
    let per_degree = TILE * a.zoom.exp2() / 360.0;
    let east = (b.lon - a.lon + 540.0).rem_euclid(360.0) - 180.0;
    [
        east * a.lat.to_radians().cos() * per_degree,
        (b.lat - a.lat) * per_degree,
        (b.zoom - a.zoom) * LEVEL_POINTS,
    ]
}

pub(crate) struct Fling {
    glide: [f64; 2],
    decay: f64,
    start: f64,
    end: f64,
    moved: [f64; 2],
}

impl Fling {
    // `speed` in points per second at lift; `glide` in degrees east and north per second.
    pub(crate) fn new(speed: f64, glide: [f64; 2], now: f64, feel: &Feel) -> Option<Fling> {
        let decay = decay(feel.pan_deceleration);
        (speed >= feel.fling_from && speed > 0.0 && glide != [0.0; 2]).then(|| Fling {
            glide,
            decay,
            start: now,
            end: (speed / feel.fling_to).ln() / decay,
            moved: [0.0; 2],
        })
    }

    fn step(&mut self, map: &mut Map, now: f64) -> bool {
        let t = (now - self.start).clamp(0.0, self.end);
        let gone = (1.0 - (-self.decay * t).exp()) / self.decay;
        let d = self.glide.map(|v| v * gone);
        map.set_camera(map.view().glide(d[0] - self.moved[0], d[1] - self.moved[1]));
        self.moved = d;
        t < self.end
    }
}

pub(crate) struct Zoom {
    from: Camera,
    at: [f64; 2],
    by: f64,
    time: f64,
    ease: Ease,
    start: f64,
}

impl Zoom {
    // `by` zoom levels about `at` over `time` seconds on `ease`.
    pub(crate) fn new(
        from: Camera,
        at: [f64; 2],
        by: f64,
        time: f64,
        ease: Ease,
        now: f64,
    ) -> Zoom {
        Zoom {
            from,
            at,
            by,
            time: ease.time(time),
            ease,
            start: now,
        }
    }

    fn step(&mut self, map: &mut Map, now: f64) -> bool {
        let k = self.ease.progress(now - self.start, self.time, 0.0);
        map.set_camera(self.from);
        map.set_camera(map.view().zoom_about(self.at, self.by * k));
        now - self.start < self.time
    }
}

fn decay(deceleration: f64) -> f64 {
    -1000.0 * deceleration.ln()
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
