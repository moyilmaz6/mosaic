use std::array::from_fn;
use std::f64::consts::{PI, TAU};

use tessera::GRID;

use crate::vec::Vec3;

pub const MAX_LAT: f64 = 85.051_128_779_806_59;
pub(crate) const MAX_TILE_ZOOM: u8 = 18;
pub(crate) const EARTH_RADIUS_M: f64 = 6_378_137.0;
pub(crate) const ALL: u8 = 0b1111;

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

// `N` rows of `N` points evenly over a tile, its corners among them.
pub(crate) fn tile_grid<const N: usize>(t: TileKey) -> [[Vec3; N]; N] {
    let n = f64::from(1u32 << t.z);
    let step = |at: u32, i: usize| (f64::from(at) + i as f64 / (N - 1) as f64) / n * TAU;
    let lons: [(f64, f64); N] = from_fn(|i| (step(t.x, i) - PI).sin_cos());
    let lats: [(f64, f64); N] = from_fn(|j| (PI - step(t.y, j)).sinh().atan().sin_cos());
    lats.map(|(z, c)| lons.map(|(sin, cos)| Vec3::new(c * cos, c * sin, z)))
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

    pub(crate) fn quadrant(self) -> u8 {
        (self.x & 1 | (self.y & 1) << 1) as u8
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

// A held tile and the part of it drawn: the quadrants of `square`, a key at or under `key`, bit i for `children()[i]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Pick {
    pub key: TileKey,
    pub square: TileKey,
    pub quadrants: u8,
}

impl Pick {
    pub(crate) fn whole(key: TileKey) -> Pick {
        Pick {
            key,
            square: key,
            quadrants: ALL,
        }
    }

    // The square on the tile's grid as x, y and side, then the quadrants; all zero for the whole tile.
    pub(crate) fn clip(self) -> [f32; 4] {
        if self == Pick::whole(self.key) {
            return [0.0; 4];
        }
        let [x, y, side] = self.frame();
        [x as f32, y as f32, side as f32, f32::from(self.quadrants)]
    }

    pub(crate) fn holds(self, at: [i16; 2]) -> bool {
        if self == Pick::whole(self.key) {
            return true;
        }
        let [x, y, side] = self.frame();
        let u = (f64::from(at[0]) - x) / side;
        let v = (f64::from(at[1]) - y) / side;
        let quadrant = u8::from(u >= 0.5) | u8::from(v >= 0.5) << 1;
        (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&v) && self.quadrants >> quadrant & 1 == 1
    }

    fn frame(self) -> [f64; 3] {
        let down = self.square.z - self.key.z;
        let side = f64::from(GRID) / f64::from(1u32 << down);
        [
            f64::from(self.square.x - (self.key.x << down)) * side,
            f64::from(self.square.y - (self.key.y << down)) * side,
            side,
        ]
    }
}
