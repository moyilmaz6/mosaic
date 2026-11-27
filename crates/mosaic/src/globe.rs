use std::f64::consts::{PI, TAU};

use crate::vec::Vec3;

// Mercator's edge: tiles stop here and the polar caps begin.
pub const MAX_LAT: f64 = 85.051_128_779_806_59;
pub(crate) const MAX_TILE_ZOOM: u8 = 18;

const X_STEPS: f64 = 4_294_967_296.0;
const Y_STEPS: f64 = 2_147_483_648.0;

pub(crate) fn world_x(lon: f64) -> u32 {
    let t = (lon + 180.0) / 360.0;
    ((t - t.floor()) * X_STEPS).round() as u64 as u32
}

pub(crate) fn world_y(lat: f64) -> u32 {
    let y = (PI - mercator(lat.to_radians())) / TAU * Y_STEPS;
    y.round().clamp(1.0, Y_STEPS - 1.0) as u32
}

pub(crate) fn mercator(lat: f64) -> f64 {
    lat.tan().asinh()
}

pub(crate) fn mercator_of(y: u32) -> f64 {
    PI - f64::from(y) / Y_STEPS * TAU
}

pub(crate) fn point(lon: f64, lat: f64) -> Vec3 {
    Vec3::new(lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin())
}

pub(crate) fn lon_lat(p: Vec3) -> (f64, f64) {
    (
        p.y.atan2(p.x).to_degrees(),
        p.z.atan2(p.x.hypot(p.y)).to_degrees(),
    )
}

pub(crate) fn tile_point(z: u8, x: f64, y: f64) -> Vec3 {
    let n = f64::from(1u32 << z);
    point(x / n * TAU - PI, (PI - y / n * TAU).sinh().atan())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TileKey {
    pub z: u8,
    pub x: u32,
    pub y: u32,
}

impl TileKey {
    pub(crate) fn parent(self) -> Option<TileKey> {
        (self.z > 0).then(|| TileKey {
            z: self.z - 1,
            x: self.x >> 1,
            y: self.y >> 1,
        })
    }

    pub(crate) fn ancestor(self, z: u8) -> TileKey {
        let up = self.z.saturating_sub(z);
        TileKey {
            z: self.z - up,
            x: self.x >> up,
            y: self.y >> up,
        }
    }

    pub(crate) fn children(self) -> [TileKey; 4] {
        let (z, x, y) = (self.z + 1, self.x * 2, self.y * 2);
        [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| TileKey {
            z,
            x: x + dx,
            y: y + dy,
        })
    }

    pub(crate) fn origin(self) -> [u32; 4] {
        let z = u32::from(self.z);
        [
            (u64::from(self.x) << (32 - z)) as u32,
            (u64::from(self.y) << (31 - z)) as u32,
            19 - z,
            18 - z,
        ]
    }
}
