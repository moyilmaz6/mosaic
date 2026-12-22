use crate::camera::{RAISED_M, View};
use crate::globe::EARTH_RADIUS_M;
use crate::gpu::{Lighting, linear};
use crate::style::{LightLook, Rgb};
use crate::vec::Vec3;

pub(crate) const SHADOW_SIDE: u32 = 2048;
pub(crate) const COVER_SIDE: u32 = 2048;
const REACH: f64 = 2.0;
// The shader's own.
const OCCLUSION_M: f64 = 10.0;
const DEPTH_STEPS: f64 = 65_536.0;
const ANCHOR_DEG: f64 = 360.0 / 4096.0;
const UP: Vec3 = Vec3::new(0.0, 0.0, 1.0);

// The one light at a zoom, in the centre's east, north, up frame.
pub(crate) struct Light {
    sun: Vec3,
    elevation: f64,
    pub shadow: f32,
    landmark_shadow: f32,
    pub occlusion: f32,
    sunlight: Rgb,
    skylight: Rgb,
}

impl Light {
    pub(crate) fn new(look: &LightLook, zoom: f32, colours: &[Rgb]) -> Light {
        let azimuth = f64::from(look.azimuth.at(zoom)).to_radians();
        let elevation = f64::from(look.elevation.at(zoom)).to_radians();
        Light {
            sun: Vec3::new(
                azimuth.sin() * elevation.cos(),
                azimuth.cos() * elevation.cos(),
                elevation.sin(),
            ),
            elevation,
            shadow: look.shadow.at(zoom),
            landmark_shadow: look.landmark_shadow.at(zoom),
            occlusion: look.occlusion.at(zoom),
            sunlight: linear(look.sun.colour(zoom, colours)),
            skylight: linear(look.sky.colour(zoom, colours)),
        }
    }

    pub(crate) fn strongest(&self) -> f32 {
        self.shadow.max(self.landmark_shadow)
    }

    // Toward the light, and the strongest shadow strength when something casts, else 0.
    pub(crate) fn sun(&self, casts: bool) -> [f32; 4] {
        let s = self.sun;
        let strength = if casts { self.strongest() } else { 0.0 };
        [s.x as f32, s.y as f32, s.z as f32, strength]
    }

    // The box over the view's ground, from the lowest ground to `RAISED_M` above the highest.
    pub(crate) fn rows(&self, view: &View) -> [[f32; 4]; 3] {
        let ground = Ground::of(view);
        let w = self.sun;
        let (u, v) = across(w);
        let side = f64::from(SHADOW_SIDE);
        let (low, high) = ground.span(w);
        let rise = RAISED_M * self.elevation.sin();
        [
            ground.row(u, ground.span(u), side),
            ground.row(v, ground.span(v), side),
            ground.row(-w, (-(high + rise), -low), DEPTH_STEPS),
        ]
    }

    // How far from its foot something `rise_m` metres high darkens the ground.
    pub(crate) fn darkens_m(&self, rise_m: f64) -> f64 {
        rise_m / self.elevation.tan() + OCCLUSION_M
    }

    // Tints at `shadow` and at `landmark_shadow`, each in the light's hue; cover rows seen from above.
    pub(crate) fn lighting(&self, view: &View, gamma: f32) -> Lighting {
        let [sun, sky] = self.tints(self.shadow);
        let [landmark_sun, landmark_sky] = self.tints(self.landmark_shadow);
        let ground = Ground::of(view);
        let (u, v) = across(UP);
        let side = f64::from(COVER_SIDE);
        Lighting {
            sun,
            sky,
            cover_x: ground.row(u, ground.span(u), side),
            cover_y: ground.row(v, ground.span(v), side),
            shape: [self.occlusion, gamma, 0.0, 0.0],
            landmark_sun,
            landmark_sky,
        }
    }

    // The sun's and the sky's tints at a shadow strength, scaled so a roof in full sun keeps its brightness.
    fn tints(&self, shadow: f32) -> [[f32; 4]; 2] {
        let ambient = 1.0 - shadow;
        let direct = shadow / self.elevation.sin() as f32;
        let full = luminance(self.skylight) * ambient + luminance(self.sunlight) * shadow;
        let scaled = |c: Rgb, k: f32| {
            let k = k / full.max(f32::MIN_POSITIVE);
            [c[0] * k, c[1] * k, c[2] * k, 0.0]
        };
        [
            scaled(self.sunlight, direct),
            scaled(self.skylight, ambient),
        ]
    }
}

fn luminance(c: Rgb) -> f32 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

fn across(w: Vec3) -> (Vec3, Vec3) {
    let level = Vec3::new(-w.y, w.x, 0.0);
    let u = match level.length() > 1e-9 {
        true => level.normalised(),
        false => Vec3::new(1.0, 0.0, 0.0),
    };
    let v = Vec3::new(
        w.y * u.z - w.z * u.y,
        w.z * u.x - w.x * u.z,
        w.x * u.y - w.y * u.x,
    );
    (u, v)
}

struct Ground {
    points: Vec<Vec3>,
    anchor: Vec3,
}

impl Ground {
    fn of(view: &View) -> Ground {
        let reach = REACH * view.eye_distance();
        let mut points: Vec<Vec3> = view
            .footprint(reach)
            .iter()
            .map(|p| Vec3::new(p[0], p[1], p[2]) * EARTH_RADIUS_M)
            .collect();
        points.push(Vec3::new(0.0, 0.0, 0.0));
        let camera = view.camera();
        let anchor_of = |d: f64| (d / ANCHOR_DEG).floor() * ANCHOR_DEG;
        let lat = camera.lat.to_radians();
        let anchor = Vec3::new(
            -(camera.lon - anchor_of(camera.lon)).to_radians() * EARTH_RADIUS_M * lat.cos(),
            -(camera.lat - anchor_of(camera.lat)).to_radians() * EARTH_RADIUS_M,
            0.0,
        );
        Ground { points, anchor }
    }

    fn span(&self, axis: Vec3) -> (f64, f64) {
        self.points
            .iter()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
                let d = axis.dot(*p);
                (lo.min(d), hi.max(d))
            })
    }

    fn row(&self, axis: Vec3, (lo, hi): (f64, f64), cells: f64) -> [f32; 4] {
        let a = axis.dot(self.anchor);
        let mut length = (((hi - lo).max(1.0).log2() * 4.0).ceil() / 4.0).exp2();
        let origin = loop {
            let step = length / cells;
            let origin = a + ((lo - a) / step).floor() * step;
            if origin + length >= hi {
                break origin;
            }
            length *= 0.25f64.exp2();
        };
        let k = EARTH_RADIUS_M / length;
        [
            (axis.x * k) as f32,
            (axis.y * k) as f32,
            (axis.z * k) as f32,
            (-origin / length) as f32,
        ]
    }
}
