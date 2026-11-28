use std::f64::consts::{PI, TAU};

use crate::globe::{
    MAX_LAT, MAX_TILE_ZOOM, TileKey, lon_lat, mercator_of, point, tile_point, world_x, world_y,
};
use crate::gpu::Globals;
use crate::vec::Vec3;

pub const MAX_ZOOM: f64 = 22.0;
const TILE_POINTS: f64 = 512.0;
const FOV_Y: f64 = 0.6435;

// Degrees; `bearing` is the compass direction at the top of the screen. It looks straight down.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub lon: f64,
    pub lat: f64,
    pub zoom: f64,
    pub bearing: f64,
}

impl Camera {
    pub fn normalised(self) -> Camera {
        Camera {
            lon: (self.lon + 180.0).rem_euclid(360.0) - 180.0,
            lat: self.lat.clamp(-MAX_LAT, MAX_LAT),
            zoom: self.zoom.clamp(0.0, MAX_ZOOM),
            bearing: self.bearing.rem_euclid(360.0),
        }
    }
}

// A camera on a viewport of a given size in device pixels, with `scale` device pixels per point; screen positions are device pixels from the top left.
#[derive(Clone, Copy, Debug)]
pub struct View {
    camera: Camera,
    width: f64,
    height: f64,
    scale: f64,
    centre: Vec3,
    right: Vec3,
    up: Vec3,
    focal: f64,
    altitude: f64,
}

impl View {
    pub fn new(camera: Camera, width: u32, height: u32, scale: f32) -> View {
        View::sized(
            camera,
            f64::from(width.max(1)),
            f64::from(height.max(1)),
            f64::from(points(scale)),
        )
    }

    fn sized(camera: Camera, width: f64, height: f64, scale: f64) -> View {
        let camera = camera.normalised();
        let (lon, lat) = (camera.lon.to_radians(), camera.lat.to_radians());
        let east = Vec3::new(-lon.sin(), lon.cos(), 0.0);
        let north = Vec3::new(-lat.sin() * lon.cos(), -lat.sin() * lon.sin(), lat.cos());
        let (sb, cb) = camera.bearing.to_radians().sin_cos();
        let focal = height / 2.0 / (FOV_Y / 2.0).tan();
        View {
            camera,
            width,
            height,
            scale,
            centre: point(lon, lat),
            right: east * cb - north * sb,
            up: east * sb + north * cb,
            focal,
            altitude: focal / (scale * points_per_radian(camera.zoom)),
        }
    }

    pub(crate) fn size(&self) -> [f64; 2] {
        [self.width, self.height]
    }

    pub(crate) fn scale(&self) -> f64 {
        self.scale
    }

    // The same eye with the screen grown by `by` of its size on each side.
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

    pub fn project(&self, lon: f64, lat: f64) -> Option<[f64; 2]> {
        self.project_point(point(lon.to_radians(), lat.to_radians()))
    }

    pub fn unproject(&self, at: [f64; 2]) -> Option<(f64, f64)> {
        let d = (self.right * (at[0] - self.width / 2.0) + self.up * (self.height / 2.0 - at[1])
            - self.centre * self.focal)
            .normalised();
        let eye = self.centre * (1.0 + self.altitude);
        let b = eye.dot(d);
        let c = self.altitude * (2.0 + self.altitude);
        let disc = b * b - c;
        if b >= 0.0 || disc < 0.0 {
            return None;
        }
        Some(lon_lat(eye + d * (c / (-b + disc.sqrt()))))
    }

    // The camera after a drag from `from` to `to`: the place grabbed stays under the pointer.
    pub fn pan(&self, from: [f64; 2], to: [f64; 2]) -> Camera {
        match self.unproject(from) {
            Some(place) => self.anchor(self.camera, place, to),
            None => self.camera,
        }
    }

    // The camera zoomed in by `by` (out when negative), keeping the place under `at` there.
    pub fn zoom_about(&self, at: [f64; 2], by: f64) -> Camera {
        let moved = Camera {
            zoom: self.camera.zoom + by,
            ..self.camera
        };
        match self.unproject(at) {
            Some(place) => self.anchor(moved, place, at),
            None => moved.normalised(),
        }
    }

    // The camera turned clockwise by `by` degrees about the screen point `at`.
    pub fn rotate_about(&self, at: [f64; 2], by: f64) -> Camera {
        let moved = Camera {
            bearing: self.camera.bearing + by,
            ..self.camera
        };
        match self.unproject(at) {
            Some(place) => self.anchor(moved, place, at),
            None => moved.normalised(),
        }
    }

    fn anchor(&self, camera: Camera, place: (f64, f64), at: [f64; 2]) -> Camera {
        let target = point(place.0.to_radians(), place.1.to_radians());
        let seen =
            |c: Camera| View::sized(c, self.width, self.height, self.scale).project_point(target);
        let mut c = camera.normalised();
        for _ in 0..12 {
            let Some(p) = seen(c) else { break };
            let err = [p[0] - at[0], p[1] - at[1]];
            if err[0].hypot(err[1]) < 1e-3 {
                break;
            }
            let step = 360.0 / (TILE_POINTS * c.zoom.exp2());
            let dlat = if c.lat + step > MAX_LAT { -step } else { step };
            let (Some(pl), Some(pm)) = (
                seen(Camera {
                    lon: c.lon + step,
                    ..c
                }),
                seen(Camera {
                    lat: c.lat + dlat,
                    ..c
                }),
            ) else {
                break;
            };
            let j = [
                [(pl[0] - p[0]) / step, (pm[0] - p[0]) / dlat],
                [(pl[1] - p[1]) / step, (pm[1] - p[1]) / dlat],
            ];
            let det = j[0][0] * j[1][1] - j[0][1] * j[1][0];
            if det.abs() < 1e-12 {
                break;
            }
            c = Camera {
                lon: c.lon - (j[1][1] * err[0] - j[0][1] * err[1]) / det,
                lat: c.lat - (j[0][0] * err[1] - j[1][0] * err[0]) / det,
                ..c
            }
            .normalised();
        }
        c
    }

    pub(crate) fn project_point(&self, p: Vec3) -> Option<[f64; 2]> {
        if p.dot(self.centre) < 1.0 / (1.0 + self.altitude) {
            return None;
        }
        let rel = p - self.centre;
        let depth = self.altitude - rel.dot(self.centre);
        Some([
            self.width / 2.0 + self.focal * rel.dot(self.right) / depth,
            self.height / 2.0 - self.focal * rel.dot(self.up) / depth,
        ])
    }

    // The globe's outline on screen: its centre and radius in device pixels.
    pub(crate) fn disc(&self) -> ([f64; 2], f64) {
        let radius = self.focal / (self.altitude * (2.0 + self.altitude)).sqrt();
        ([self.width / 2.0, self.height / 2.0], radius)
    }

    pub(crate) fn tile_zoom(&self) -> u8 {
        let z = self.camera.zoom + self.camera.lat.to_radians().cos().log2();
        z.floor().clamp(0.0, f64::from(MAX_TILE_ZOOM)) as u8
    }

    pub(crate) fn cover(&self, z: u8) -> Vec<TileKey> {
        let mut out = Vec::new();
        let mut stack = vec![TileKey { z: 0, x: 0, y: 0 }];
        while let Some(t) = stack.pop() {
            if t.z >= 3 && !self.sees_tile(t) {
                continue;
            }
            if t.z == z {
                out.push(t);
            } else {
                stack.extend(t.children());
            }
        }
        out.sort_unstable_by_key(|t| (t.y, t.x));
        out
    }

    fn sees_tile(&self, t: TileKey) -> bool {
        let (x, y) = (f64::from(t.x), f64::from(t.y));
        let mid = tile_point(t.z, x + 0.5, y + 0.5);
        let mut radius = 0.0f64;
        for i in 0..3 {
            for j in 0..3 {
                let p = tile_point(t.z, x + f64::from(i) * 0.5, y + f64::from(j) * 0.5);
                radius = radius.max(2.0 * ((p - mid).length() / 2.0).asin());
            }
        }
        self.sees(mid, radius * 1.1)
    }

    fn sees(&self, p: Vec3, radius: f64) -> bool {
        let horizon = (1.0 / (1.0 + self.altitude)).acos();
        if p.dot(self.centre).clamp(-1.0, 1.0).acos() > horizon + radius {
            return false;
        }
        let chord = 2.0 * (radius.min(PI) / 2.0).sin();
        let rel = p - self.centre * (1.0 + self.altitude);
        let (f, x, y) = (-rel.dot(self.centre), rel.dot(self.right), rel.dot(self.up));
        let (tx, ty) = (
            self.width / 2.0 / self.focal,
            self.height / 2.0 / self.focal,
        );
        let (kx, ky) = (chord * tx.hypot(1.0), chord * ty.hypot(1.0));
        tx * f - x >= -kx && tx * f + x >= -kx && ty * f - y >= -ky && ty * f + y >= -ky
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
                self.altitude as f32,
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
        }
    }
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
