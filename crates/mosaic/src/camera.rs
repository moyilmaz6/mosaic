use std::f64::consts::{PI, TAU};

use crate::feel::Tilts;
use crate::globe::{
    EARTH_RADIUS_M, MAX_LAT, MAX_TILE_ZOOM, TileKey, lon_lat, mercator_of, point, tile_grid,
    world_x, world_y,
};
use crate::gpu::Globals;
use crate::vec::Vec3;

pub const MAX_ZOOM: f64 = 22.0;
pub const MAX_TILT: f64 = 60.0;
pub(crate) const RAISED_M: f64 = 1000.0;
const TILE_POINTS: f64 = 512.0;
const FOV_Y: f64 = 0.6435;
const NEAR: f64 = 1.0 / 64.0;
const MAX_COVER: usize = 128;
const LOD_SLACK: f64 = 1.0;
const COVER_TRIES: u8 = 4;
const SEEN_FROM: u8 = 3;
const SAMPLES: usize = 5;
const TURN_STEP: f64 = 0.25;
const REGION_SIDE: u32 = 16;
const REGION_STEPS: u32 = 24;
const FIT_STEPS: u32 = 40;
const FIT_ZOOM_STEP: f64 = 0.125;
const FIT_KEEPS: u32 = 8;

// Degrees; `bearing` is the compass direction at the top of the screen, `tilt` the eye's angle from straight down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub lon: f64,
    pub lat: f64,
    pub zoom: f64,
    pub bearing: f64,
    pub tilt: f64,
}

impl Camera {
    pub fn normalised(self) -> Camera {
        let zoom = self.zoom.clamp(0.0, MAX_ZOOM);
        Camera {
            lon: (self.lon + 180.0).rem_euclid(360.0) - 180.0,
            lat: self.lat.clamp(-MAX_LAT, MAX_LAT),
            zoom,
            bearing: self.bearing.rem_euclid(360.0),
            tilt: self.tilt.clamp(0.0, MAX_TILT),
        }
    }
}

// Degrees; `west` past `east` crosses the date line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub west: f64,
    pub south: f64,
    pub east: f64,
    pub north: f64,
}

impl Bounds {
    pub fn is_valid(&self) -> bool {
        [self.west, self.east]
            .iter()
            .all(|v| v.is_finite() && v.abs() <= 180.0)
            && [self.south, self.north]
                .iter()
                .all(|v| v.is_finite() && v.abs() <= 90.0)
            && self.south <= self.north
    }

    fn width(&self) -> f64 {
        match self.east - self.west {
            d if d >= 0.0 => d,
            d => d + 360.0,
        }
    }

    fn holds_lon(&self, lon: f64) -> bool {
        (lon - self.west).rem_euclid(360.0) <= self.width()
    }

    fn clamp(&self, lon: f64, lat: f64) -> (f64, f64) {
        let lat = lat.clamp(self.south, self.north);
        if self.holds_lon(lon) {
            return (lon, lat);
        }
        let away = |edge: f64| (lon - edge + 540.0).rem_euclid(360.0) - 180.0;
        match away(self.west).abs() <= away(self.east).abs() {
            true => (self.west, lat),
            false => (self.east, lat),
        }
    }

    // Points along the edges, for fitting a camera around the box.
    pub fn outline(&self) -> Vec<(f64, f64)> {
        const ALONG: u32 = 8;
        let mut out = Vec::new();
        for i in 0..=ALONG {
            let t = f64::from(i) / f64::from(ALONG);
            let lon = self.west + self.width() * t;
            let lon = (lon + 180.0).rem_euclid(360.0) - 180.0;
            let lat = self.south + (self.north - self.south) * t;
            out.extend([
                (lon, self.south),
                (lon, self.north),
                (self.west, lat),
                (self.east, lat),
            ]);
        }
        out
    }
}

// What the app lets the camera do: a zoom range, a box the centre may not leave, and the most tilt by zoom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Limits {
    pub min_zoom: f64,
    pub max_zoom: f64,
    pub bounds: Option<Bounds>,
    pub max_tilt: Tilts,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            min_zoom: 0.0,
            max_zoom: MAX_ZOOM,
            bounds: None,
            max_tilt: Tilts::default(),
        }
    }
}

impl Limits {
    pub fn is_valid(&self) -> bool {
        (0.0..=MAX_ZOOM).contains(&self.min_zoom)
            && (0.0..=MAX_ZOOM).contains(&self.max_zoom)
            && self.min_zoom <= self.max_zoom
            && self.bounds.is_none_or(|b| b.is_valid())
    }

    pub fn clamp(&self, camera: Camera) -> Camera {
        let camera = camera.normalised();
        let zoom = camera.zoom.clamp(self.min_zoom, self.max_zoom);
        let (lon, lat) = match self.bounds {
            Some(b) => b.clamp(camera.lon, camera.lat),
            None => (camera.lon, camera.lat),
        };
        Camera {
            lon,
            lat,
            zoom,
            tilt: camera.tilt.min(self.max_tilt.at(zoom)),
            ..camera
        }
    }
}

// What is on screen: a box that covers it, and whether the whole globe shows; a pole in view reaches ±90 all round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Region {
    pub bounds: Bounds,
    pub whole: bool,
}

// Sizes and screen positions in device pixels from the top left; `scale` device pixels per point.
#[derive(Clone, Copy, Debug)]
pub struct View {
    camera: Camera,
    limits: Limits,
    width: f64,
    height: f64,
    scale: f64,
    target: Vec3,
    east: Vec3,
    north: Vec3,
    right: Vec3,
    ahead: Vec3,
    cos_tilt: f64,
    sin_tilt: f64,
    focal: f64,
    orbit: f64,
    near: f64,
}

impl View {
    pub fn new(camera: Camera, width: u32, height: u32, scale: f32, limits: Limits) -> View {
        View::sized(
            camera,
            f64::from(width.max(1)),
            f64::from(height.max(1)),
            f64::from(points(scale)),
            limits,
        )
    }

    fn sized(camera: Camera, width: f64, height: f64, scale: f64, limits: Limits) -> View {
        let camera = limits.clamp(camera);
        let (lon, lat) = (camera.lon.to_radians(), camera.lat.to_radians());
        let east = Vec3::new(-lon.sin(), lon.cos(), 0.0);
        let north = Vec3::new(-lat.sin() * lon.cos(), -lat.sin() * lon.sin(), lat.cos());
        let (sb, cb) = camera.bearing.to_radians().sin_cos();
        let (sin_tilt, cos_tilt) = camera.tilt.to_radians().sin_cos();
        let focal = height / 2.0 / (FOV_Y / 2.0).tan();
        let orbit = focal / (scale * points_per_radian(camera.zoom));
        View {
            camera,
            limits,
            width,
            height,
            scale,
            target: point(lon, lat),
            east,
            north,
            right: east * cb - north * sb,
            ahead: east * sb + north * cb,
            cos_tilt,
            sin_tilt,
            focal,
            orbit,
            near: orbit * NEAR,
        }
    }

    pub(crate) fn size(&self) -> [f64; 2] {
        [self.width, self.height]
    }

    pub(crate) fn scale(&self) -> f64 {
        self.scale
    }

    pub(crate) fn grown(&self, by: f64) -> View {
        View {
            width: self.width * (1.0 + 2.0 * by),
            height: self.height * (1.0 + 2.0 * by),
            ..*self
        }
    }

    pub fn camera(&self) -> Camera {
        self.camera
    }

    // The same view held by other limits.
    pub fn within(&self, limits: Limits) -> View {
        View::sized(self.camera, self.width, self.height, self.scale, limits)
    }

    pub(crate) fn centred(&self, lon: f64, lat: f64) -> View {
        let camera = Camera {
            lon,
            lat,
            ..self.camera
        };
        self.with(camera)
    }

    fn with(&self, camera: Camera) -> View {
        View::sized(camera, self.width, self.height, self.scale, self.limits)
    }

    pub fn project(&self, lon: f64, lat: f64) -> Option<[f64; 2]> {
        self.project_point(point(lon.to_radians(), lat.to_radians()))
    }

    pub fn unproject(&self, at: [f64; 2]) -> Option<(f64, f64)> {
        self.hit(self.ray(at)).map(lon_lat)
    }

    // The globe turns the grabbed place toward the pointer, north kept; a pointer past the globe holds its rim.
    pub fn pan(&self, from: [f64; 2], to: [f64; 2]) -> Camera {
        let (Some(a), Some(b)) = (self.grip(from), self.grip(to)) else {
            return self.camera;
        };
        let steps = (a.dot(b).clamp(-1.0, 1.0).acos() / TURN_STEP.to_radians())
            .ceil()
            .max(1.0);
        let along = |k: f64| [0, 1].map(|i| from[i] + (to[i] - from[i]) * k / steps);
        let mut view = *self;
        for k in 0..steps as u32 {
            let k = f64::from(k);
            if let Some(place) = view.grip(along(k)) {
                view = view.turned(place, along(k + 1.0));
            }
        }
        view.camera
    }

    // The camera zoomed in by `by` (out when negative), keeping the place under `at` there.
    pub fn zoom_about(&self, at: [f64; 2], by: f64) -> Camera {
        let moved = Camera {
            zoom: self.camera.zoom + by,
            ..self.camera
        };
        match self.hit(self.ray(at)) {
            Some(place) => self.anchor(moved, place, at),
            None => self.limits.clamp(moved),
        }
    }

    // The camera turned clockwise by `by` degrees about the screen point `at`.
    pub fn rotate_about(&self, at: [f64; 2], by: f64) -> Camera {
        let moved = Camera {
            bearing: self.camera.bearing + by,
            ..self.camera
        };
        match self.hit(self.ray(at)) {
            Some(place) => self.anchor(moved, place, at),
            None => self.limits.clamp(moved),
        }
    }

    pub fn tilt_by(&self, by: f64) -> Camera {
        self.limits.clamp(Camera {
            tilt: self.camera.tilt + by,
            ..self.camera
        })
    }

    // A box covering what is on screen: the edge, or where it leaves the globe, sampled; poles checked apart.
    pub fn region(&self) -> Region {
        let (w, h) = (self.width, self.height);
        let n = f64::from(REGION_SIDE);
        let centre = [w / 2.0, h / 2.0];
        let mut whole = true;
        let mut places = Vec::new();
        for k in 0..4 * REGION_SIDE {
            let t = f64::from(k % REGION_SIDE) / n;
            let at = match k / REGION_SIDE {
                0 => [w * t, 0.0],
                1 => [w, h * t],
                2 => [w * (1.0 - t), h],
                _ => [0.0, h * (1.0 - t)],
            };
            let towards = |f: f64| [0, 1].map(|i| centre[i] + (at[i] - centre[i]) * f);
            let place = match self.hit(self.ray(at)) {
                Some(p) => {
                    whole = false;
                    p
                }
                None => {
                    let (mut inside, mut outside) = (0.0, 1.0);
                    for _ in 0..REGION_STEPS {
                        let mid = (inside + outside) / 2.0;
                        match self.hit(self.ray(towards(mid))) {
                            Some(_) => inside = mid,
                            None => outside = mid,
                        }
                    }
                    let Some(p) = self.hit(self.ray(towards(inside))) else {
                        continue;
                    };
                    p
                }
            };
            places.push(lon_lat(place));
        }
        let shows = |lat: f64| {
            self.project(0.0, lat)
                .is_some_and(|[x, y]| (0.0..=w).contains(&x) && (0.0..=h).contains(&y))
        };
        let (north, south) = (shows(90.0), shows(-90.0));
        let lat =
            |pick: fn(f64, f64) -> f64, start: f64| places.iter().map(|p| p.1).fold(start, pick);
        let (mut west, mut east) = covering_lons(places.iter().map(|p| p.0).collect());
        if north || south {
            (west, east) = (-180.0, 180.0);
        }
        Region {
            bounds: Bounds {
                west,
                south: if south { -90.0 } else { lat(f64::min, 90.0) },
                east,
                north: if north { 90.0 } else { lat(f64::max, -90.0) },
            },
            whole,
        }
    }

    // The most zoomed camera showing every place inside `inset` (top, left, bottom, right px); `None` without room.
    // Where no zoom does, as much of the inset is kept as still shows them all, or else their middle.
    pub fn fit(
        &self,
        places: &[(f64, f64)],
        inset: [f64; 4],
        bearing: f64,
        tilt: f64,
    ) -> Option<Camera> {
        let [top, left, bottom, right] = inset;
        if places.is_empty()
            || left + right >= self.width
            || top + bottom >= self.height
            || inset.iter().any(|v| !v.is_finite() || *v < 0.0)
        {
            return None;
        }
        let units: Vec<Vec3> = places
            .iter()
            .map(|&(lon, lat)| point(lon.to_radians(), lat.to_radians()))
            .collect();
        let sum = units.iter().fold(Vec3::new(0.0, 0.0, 0.0), |a, &b| a + b);
        let mid = match sum.length() > 1e-9 {
            true => sum.normalised(),
            false => units[0],
        };
        let (lon, lat) = lon_lat(mid);
        let camera = |zoom: f64, [top, left, bottom, right]: [f64; 4]| {
            let centred = self.with(Camera {
                lon,
                lat,
                zoom,
                bearing,
                tilt,
            });
            let centre = [self.width / 2.0, self.height / 2.0];
            let middle = [
                centre[0] + (left - right) / 2.0,
                centre[1] + (top - bottom) / 2.0,
            ];
            centred.with(centred.pan(centre, middle))
        };
        let shows = |places: &[Vec3], zoom: f64, inset: [f64; 4]| {
            let [top, left, bottom, right] = inset;
            let view = camera(zoom, inset);
            places.iter().all(|&p| {
                view.project_point(p).is_some_and(|[x, y]| {
                    (left..=self.width - right).contains(&x)
                        && (top..=self.height - bottom).contains(&y)
                })
            })
        };
        // Too far out the globe is smaller than the inset leaves room beside, so a wider zoom may show less.
        let (least, most) = (self.limits.min_zoom, self.limits.max_zoom);
        let closest = |inset: [f64; 4]| {
            let steps = ((most - least) / FIT_ZOOM_STEP).ceil() as u32;
            let mut low = (0..=steps)
                .map(|i| (most - f64::from(i) * FIT_ZOOM_STEP).max(least))
                .find(|&zoom| shows(&units, zoom, inset))?;
            let mut high = (low + FIT_ZOOM_STEP).min(most);
            for _ in 0..FIT_STEPS {
                let zoom = (low + high) / 2.0;
                match shows(&units, zoom, inset) {
                    true => low = zoom,
                    false => high = zoom,
                }
            }
            Some(camera(low, inset).camera)
        };
        let kept = || {
            (0..=FIT_KEEPS)
                .rev()
                .map(|k| inset.map(|v| v * f64::from(k) / f64::from(FIT_KEEPS)))
        };
        kept().find_map(closest).or_else(|| {
            let inset = kept().find(|&inset| shows(&[mid], least, inset));
            Some(camera(least, inset.unwrap_or_default()).camera)
        })
    }

    fn turned(&self, place: Vec3, at: [f64; 2]) -> View {
        let Some(under) = self.grip(at) else {
            return *self;
        };
        let axis = under.cross(place);
        let sin = axis.length();
        if sin <= 0.0 {
            return *self;
        }
        let angle = sin.atan2(under.dot(place));
        let steps = (angle / TURN_STEP.to_radians()).ceil();
        let axis = axis * (1.0 / sin);
        let (s, c) = (angle / steps).sin_cos();
        let mut view = *self;
        for _ in 0..steps as u32 {
            let t = view.target;
            let (lon, lat) = lon_lat(t * c + axis.cross(t) * s + axis * (axis.dot(t) * (1.0 - c)));
            view = view.centred(lon, lat);
        }
        view
    }

    // Carried `east` and `north` degrees of arc on a fixed heading, north kept, never past `MAX_LAT`.
    pub fn glide(&self, east: f64, north: f64) -> Camera {
        let arc = east.hypot(north);
        if arc <= 0.0 {
            return self.camera;
        }
        let steps = (arc / TURN_STEP).ceil();
        let (s, c) = (arc / steps).to_radians().sin_cos();
        let (e, n) = (east / arc, north / arc);
        let mut view = *self;
        for _ in 0..steps as u32 {
            let (lon, lat) = lon_lat(view.target * c + (view.east * e + view.north * n) * s);
            view = view.centred(lon, lat);
        }
        view.camera
    }

    fn anchor(&self, camera: Camera, place: Vec3, at: [f64; 2]) -> Camera {
        let view = self.with(camera);
        let Some(g) = view.grip(at) else {
            return view.camera;
        };
        let (e, n, u) = (g.dot(view.east), g.dot(view.north), g.dot(view.target));
        let most = MAX_LAT.to_radians();
        let (rise, tip) = ((place.z / n.hypot(u)).clamp(-1.0, 1.0).asin(), n.atan2(u));
        let (lon, lat) = [rise - tip, PI - rise - tip]
            .map(|lat| {
                let lat = lat.sin().atan2(lat.cos()).clamp(-most, most);
                let lon = place.y.atan2(place.x) - e.atan2(u * lat.cos() - n * lat.sin());
                (lon, lat)
            })
            .into_iter()
            .max_by(|a, b| {
                let near = |(lon, lat)| point(lon, lat).dot(self.target);
                near(*a).total_cmp(&near(*b))
            })
            .unwrap_or_default();
        self.limits.clamp(Camera {
            lon: lon.to_degrees(),
            lat: lat.to_degrees(),
            ..view.camera
        })
    }

    fn grip(&self, at: [f64; 2]) -> Option<Vec3> {
        let d = self.ray(at);
        self.hit(d).or_else(|| {
            let eye = self.eye();
            let out = eye.length();
            let up = eye * (1.0 / out);
            let side = d - up * up.dot(d);
            let across = side.length();
            (across > 0.0)
                .then(|| up * (1.0 / out) + side * ((1.0 - 1.0 / (out * out)).sqrt() / across))
        })
    }

    fn eye(&self) -> Vec3 {
        self.target * (1.0 + self.orbit * self.cos_tilt) - self.ahead * (self.orbit * self.sin_tilt)
    }

    fn forward(&self) -> Vec3 {
        self.ahead * self.sin_tilt - self.target * self.cos_tilt
    }

    fn up(&self) -> Vec3 {
        self.ahead * self.cos_tilt + self.target * self.sin_tilt
    }

    fn ray(&self, at: [f64; 2]) -> Vec3 {
        (self.right * (at[0] - self.width / 2.0)
            + self.up() * (self.height / 2.0 - at[1])
            + self.forward() * self.focal)
            .normalised()
    }

    fn hit(&self, d: Vec3) -> Option<Vec3> {
        let eye = self.eye();
        let b = eye.dot(d);
        let c = self.orbit * (2.0 * self.cos_tilt + self.orbit);
        let disc = b * b - c;
        if b >= 0.0 || disc < 0.0 {
            return None;
        }
        Some(eye + d * (c / (-b + disc.sqrt())))
    }

    pub(crate) fn project_point(&self, p: Vec3) -> Option<[f64; 2]> {
        let (s, c, d) = (self.sin_tilt, self.cos_tilt, self.orbit);
        let k = 1.0 + d * c;
        if p.dot(self.target) - p.dot(self.ahead) * (d * s / k) < 1.0 / k {
            return None;
        }
        let rel = p - self.target;
        let (a, z) = (rel.dot(self.ahead), rel.dot(self.target));
        let depth = d + a * s - z * c;
        if depth < self.near {
            return None;
        }
        let up = a * c + z * s;
        Some([
            self.width / 2.0 + self.focal * rel.dot(self.right) / depth,
            self.height / 2.0 - self.focal * up / depth,
        ])
    }

    // The depth of flat ground at a screen point's row over its depth at the centre, at least 1; `None` above its horizon.
    pub(crate) fn depth_ratio(&self, at: [f64; 2]) -> Option<f64> {
        let rise = self.sin_tilt / self.cos_tilt * (self.height / 2.0 - at[1]) / self.focal;
        let below = 1.0 - rise;
        (below > 0.0).then(|| (1.0 / below).max(1.0))
    }

    pub(crate) fn on_globe(&self, r: [f64; 4]) -> bool {
        [[r[0], r[1]], [r[2], r[1]], [r[0], r[3]], [r[2], r[3]]]
            .into_iter()
            .all(|at| self.hit(self.ray(at)).is_some())
    }

    pub(crate) fn cover(&self) -> Vec<TileKey> {
        let zc = self.camera.zoom + self.camera.lat.to_radians().cos().log2();
        let (eye, orbit) = (self.eye(), self.orbit);
        let tile_zoom = |z: f64| z.floor().clamp(0.0, f64::from(MAX_TILE_ZOOM)) as u8;
        let mut slack = LOD_SLACK;
        let mut tries = 1;
        loop {
            let out = self.walk(|t, mid, radius| {
                if t.z < SEEN_FROM {
                    return tile_zoom(zc);
                }
                let nearest = ((mid - eye).length() - chord(radius)).max(orbit);
                tile_zoom(zc - ((nearest / orbit).log2() - slack).max(0.0))
            });
            if out.len() <= MAX_COVER || tries == COVER_TRIES {
                return out;
            }
            slack += 1.0;
            tries += 1;
        }
    }

    pub(crate) fn cover_at(&self, z: u8) -> Vec<TileKey> {
        self.walk(|_, _, _| z)
    }

    fn walk(&self, zoom: impl Fn(TileKey, Vec3, f64) -> u8) -> Vec<TileKey> {
        let mut out = Vec::new();
        let mut stack = vec![TileKey { z: 0, x: 0, y: 0 }];
        while let Some(t) = stack.pop() {
            let (mid, radius) = bounds(t);
            if t.z >= SEEN_FROM && !self.sees(t, mid, radius) {
                continue;
            }
            if t.z >= zoom(t, mid, radius) {
                out.push(t);
            } else {
                stack.extend(t.children());
            }
        }
        out.sort_unstable_by_key(|t| (t.z, t.y, t.x));
        out
    }

    // Whether a ball around `p`, or what stands up to `rise_m` metres above it, may lie in the picture.
    pub(crate) fn meets(&self, p: Vec3, chord: f64, rise_m: f64) -> bool {
        let rel = p - self.eye();
        (self.sides().iter())
            .all(|side| side.dot(rel) + lift(*side, p, rise_m) >= -chord * side.length())
    }

    // The planes through the eye and the picture's sides, pointing in.
    fn sides(&self) -> [Vec3; 4] {
        let (forward, right, up) = (self.forward(), self.right, self.up());
        let across = forward * (self.width / 2.0 / self.focal);
        let along = forward * (self.height / 2.0 / self.focal);
        [across - right, across + right, along - up, along + up]
    }

    fn sees(&self, t: TileKey, p: Vec3, radius: f64) -> bool {
        let (s, c, d) = (self.sin_tilt, self.cos_tilt, self.orbit);
        let k = 1.0 + d * c;
        let length = k.hypot(d * s);
        let horizon = (1.0 / length).acos();
        let toward = p.dot(self.target) * (k / length) - p.dot(self.ahead) * (d * s / length);
        if toward.clamp(-1.0, 1.0).acos() > horizon + radius {
            return false;
        }
        if !self.meets(p, chord(radius), RAISED_M) {
            return false;
        }
        let eye = self.eye();
        let grid: [[Vec3; SAMPLES]; SAMPLES] = tile_grid(t);
        let mut spare = 0.0f64;
        for rows in grid.windows(2) {
            for i in 1..SAMPLES {
                let across = (rows[0][i - 1] - rows[1][i])
                    .length()
                    .max((rows[0][i] - rows[1][i - 1]).length());
                spare = spare.max(across / 2.0 * 1.1);
            }
        }
        self.sides().iter().all(|&inward| {
            let norm = inward.length();
            grid.as_flattened()
                .iter()
                .map(|&q| inward.dot(q - eye) + lift(inward, q, RAISED_M))
                .fold(f64::NEG_INFINITY, f64::max)
                >= -spare * norm
        })
    }

    // Least over the corners of 1 − the globe centre's distance to the corner ray in radii; away counts −1.
    pub(crate) fn edge_depth(&self) -> f64 {
        let (w, h) = (self.width, self.height);
        let to_centre = -self.eye();
        [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]]
            .into_iter()
            .map(|at| {
                let along = to_centre.dot(self.ray(at));
                match along > 0.0 {
                    true => 1.0 - (to_centre.dot(to_centre) - along * along).max(0.0).sqrt(),
                    false => -1.0,
                }
            })
            .fold(f64::INFINITY, f64::min)
    }

    // Eye to the tile's middle, in Earth radii.
    pub(crate) fn distance(&self, key: TileKey) -> f64 {
        (bounds(key).0 - self.eye()).length()
    }

    // Eye to the view's centre, in Earth radii.
    pub(crate) fn eye_distance(&self) -> f64 {
        self.orbit
    }

    // The view depth in Earth radii at which the ground is seen at `zoom`.
    pub(crate) fn depth_at(&self, zoom: f64) -> f64 {
        self.orbit * (self.camera.zoom - zoom).exp2()
    }

    // A lower bound on the view depth of any point of the tile, in Earth radii.
    pub(crate) fn least_depth(&self, key: TileKey) -> f64 {
        let (mid, radius) = bounds(key);
        (mid - self.eye()).dot(self.forward()) - chord(radius)
    }

    // Corners clockwise from top left in the centre's east, north, up frame; a far corner is held at `reach`.
    pub(crate) fn footprint(&self, reach: f64) -> [[f64; 3]; 4] {
        let (w, h) = (self.width, self.height);
        [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]].map(|at| {
            let d = self.ray(at);
            match self.hit(d).filter(|p| (*p - self.target).length() <= reach) {
                Some(p) => [
                    p.dot(self.east),
                    p.dot(self.north),
                    p.dot(self.target) - 1.0,
                ],
                None => {
                    let (mut e, mut n) = (d.dot(self.east), d.dot(self.north));
                    let length = e.hypot(n);
                    if length > 1e-12 {
                        (e, n) = (e / length, n / length);
                    } else {
                        (e, n) = (self.ahead.dot(self.east), self.ahead.dot(self.north));
                    }
                    let (s, c) = (2.0 * (reach / 2.0).clamp(0.0, 1.0).asin()).sin_cos();
                    [e * s, n * s, c - 1.0]
                }
            }
        })
    }

    pub(crate) fn globals(&self) -> Globals {
        let (cx, cy) = (world_x(self.camera.lon), world_y(self.camera.lat));
        let m = mercator_of(cy);
        let (sb, cb) = self.camera.bearing.to_radians().sin_cos();
        Globals {
            centre: [cx, cy, 0, 0],
            frame: [
                m as f32,
                m.tanh() as f32,
                (1.0 / m.cosh()) as f32,
                self.orbit as f32,
            ],
            screen: [
                cb as f32,
                sb as f32,
                (2.0 * self.focal / self.width) as f32,
                (2.0 * self.focal / self.height) as f32,
            ],
            pixels: [
                (self.width / 2.0) as f32,
                (self.height / 2.0) as f32,
                ((19.0 - self.camera.zoom).exp2() / self.scale) as f32,
                0.0,
            ],
            tilt: [
                self.cos_tilt as f32,
                self.sin_tilt as f32,
                self.near as f32,
                (1.0 / EARTH_RADIUS_M) as f32,
            ],
            sun: [0.0, 0.0, 1.0, 0.0],
            shadow_x: [0.0; 4],
            shadow_y: [0.0; 4],
            shadow_z: [0.0; 4],
            haze: [0.0; 4],
        }
    }
}

fn bounds(t: TileKey) -> (Vec3, f64) {
    let grid: [[Vec3; 3]; 3] = tile_grid(t);
    let mid = grid[1][1];
    let mut radius = 0.0f64;
    for &p in grid.as_flattened() {
        radius = radius.max(2.0 * ((p - mid).length() / 2.0).asin());
    }
    (mid, radius * 1.1)
}

fn covering_lons(mut lons: Vec<f64>) -> (f64, f64) {
    lons.sort_unstable_by(f64::total_cmp);
    let (Some(&first), Some(&last)) = (lons.first(), lons.last()) else {
        return (-180.0, 180.0);
    };
    let mut gap = (first + 360.0 - last, first, last);
    for w in lons.windows(2) {
        if w[1] - w[0] > gap.0 {
            gap = (w[1] - w[0], w[1], w[0]);
        }
    }
    (gap.1, gap.2)
}

// How far inside a plane through the eye, pointing in, the top of `rise_m` metres above a place lies past the place.
fn lift(inward: Vec3, at: Vec3, rise_m: f64) -> f64 {
    (inward.dot(at) * rise_m / EARTH_RADIUS_M).max(0.0)
}

fn chord(angle: f64) -> f64 {
    2.0 * (angle.min(PI) / 2.0).sin()
}

pub(crate) fn points_per_radian(zoom: f64) -> f64 {
    TILE_POINTS * zoom.exp2() / TAU
}

// Device pixels per point: a positive finite scale, else 1.
pub fn points(scale: f32) -> f32 {
    if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Guards against a fit that spins the globe to a pole and shows none of its places: far apart, a card over the map.
    #[test]
    fn far_places_beside_a_card_stay_in_view() {
        let camera = Camera {
            lon: 0.0,
            lat: 0.0,
            zoom: 12.0,
            bearing: 0.0,
            tilt: 0.0,
        };
        let view = View::new(camera, 412, 915, 1.0, Limits::default());
        let shown = |places: &[(f64, f64)], bottom: f64, below: f64| {
            let fit = view.fit(places, [60.0, 24.0, bottom, 24.0], 0.0, 0.0);
            let fit = view.with(fit.expect("room beside the card"));
            places.iter().all(|&(lon, lat)| {
                fit.project(lon, lat).is_some_and(|[x, y]| {
                    (0.0..=412.0).contains(&x) && (0.0..=915.0 - below).contains(&y)
                })
            })
        };
        let (istanbul, new_york, sydney) = ((29.0, 41.0), (-74.0, 40.7), (151.2, -33.9));
        assert!(shown(&[istanbul, new_york], 450.0, 450.0));
        assert!(shown(&[istanbul, sydney], 450.0, 0.0));
    }
}
