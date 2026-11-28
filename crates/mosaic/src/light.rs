use crate::camera::{RAISED_M, View};
use crate::globe::EARTH_RADIUS_M;
use crate::style::LightLook;
use crate::vec::Vec3;

pub(crate) const SHADOW_SIDE: u32 = 2048;
const REACH: f64 = 2.0;
const DEPTH_STEPS: f64 = 65_536.0;
// The ground grid, in degrees, the shadow map's texels are snapped against while the centre pans inside one cell.
const ANCHOR_DEG: f64 = 360.0 / 4096.0;

// The one light at a zoom, in the centre's east, north, up frame.
pub(crate) struct Light {
    sun: Vec3,
    elevation: f64,
    pub shadow: f32,
}

impl Light {
    pub(crate) fn new(look: &LightLook, zoom: f32) -> Light {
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
        }
    }

    // Toward the light, and the shadow strength when something casts, else 0.
    pub(crate) fn sun(&self, casts: bool) -> [f32; 4] {
        let s = self.sun;
        let strength = if casts { self.shadow } else { 0.0 };
        [s.x as f32, s.y as f32, s.z as f32, strength]
    }

    // The shadow map's u, v and depth rows: the box over the view's ground, from the lowest ground to `RAISED_M` above the highest.
    pub(crate) fn rows(&self, view: &View) -> [[f32; 4]; 3] {
        let reach = REACH * view.eye_distance();
        let mut ground: Vec<Vec3> = view
            .footprint(reach)
            .iter()
            .map(|p| Vec3::new(p[0], p[1], p[2]) * EARTH_RADIUS_M)
            .collect();
        ground.push(Vec3::new(0.0, 0.0, 0.0));
        let w = self.sun;
        let across = Vec3::new(-w.y, w.x, 0.0);
        let u = match across.length() > 1e-9 {
            true => across.normalised(),
            false => Vec3::new(1.0, 0.0, 0.0),
        };
        let v = Vec3::new(
            w.y * u.z - w.z * u.y,
            w.z * u.x - w.x * u.z,
            w.x * u.y - w.y * u.x,
        );
        let camera = view.camera();
        let anchor_of = |d: f64| (d / ANCHOR_DEG).floor() * ANCHOR_DEG;
        let lat = camera.lat.to_radians();
        let anchor = Vec3::new(
            -(camera.lon - anchor_of(camera.lon)).to_radians() * EARTH_RADIUS_M * lat.cos(),
            -(camera.lat - anchor_of(camera.lat)).to_radians() * EARTH_RADIUS_M,
            0.0,
        );
        let span = |axis: Vec3| {
            ground
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
                    let d = axis.dot(*p);
                    (lo.min(d), hi.max(d))
                })
        };
        let row = |axis: Vec3, (lo, hi): (f64, f64), cells: f64| {
            let a = axis.dot(anchor);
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
        };
        let side = f64::from(SHADOW_SIDE);
        let (low, high) = span(w);
        let rise = RAISED_M * self.elevation.sin();
        [
            row(u, span(u), side),
            row(v, span(v), side),
            row(-w, (-(high + rise), -low), DEPTH_STEPS),
        ]
    }
}
