use std::f64::consts::PI;

use kiln_math as math;

use crate::Node;

// One grid step = 16 world units: 2^15 steps per z13 cell, 2^28 across the world.
pub const GRID_SHIFT: u32 = 4;
pub const GRID_STEPS: u32 = 1 << (32 - GRID_SHIFT);

// World position in grid steps: x in 0..=2^28 (the east edge), y in 0..2^28.
pub type Pos = [u32; 2];

// 2^32 units across the world, y down; every stored position is a grid point. x runs 0..=2^32:
// lon -180 is 0 and lon +180 is 2^32, the east edge, which belongs to the last column.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WorldXY {
    pub x: u64,
    pub y: u32,
}

impl From<Pos> for WorldXY {
    #[inline]
    fn from([x, y]: Pos) -> WorldXY {
        WorldXY {
            x: u64::from(x) << GRID_SHIFT,
            y: y << GRID_SHIFT,
        }
    }
}

impl WorldXY {
    // The east edge read as the west edge: one key for both sides of the 180° line.
    pub fn wrapped(self) -> WorldXY {
        WorldXY {
            x: self.x % (1 << 32),
            y: self.y,
        }
    }
}

// Unwrapped world units: x may lie outside 0..2^32 (another world copy).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WorldRect {
    pub min_x: i64,
    pub min_y: i64,
    pub max_x: i64,
    pub max_y: i64,
}

const MAX_LAT: f64 = 85.051_128_779_806_59;

// Web Mercator, latitude clamped, then `grid_point`.
pub fn project(lon: f64, lat: f64) -> WorldXY {
    project_pos(lon, lat).into()
}

// `project` in grid steps.
#[inline]
pub fn project_pos(lon: f64, lat: f64) -> Pos {
    const WORLD: f64 = 4_294_967_296.0;
    let lat = lat.clamp(-MAX_LAT, MAX_LAT).to_radians();
    let x = (lon + 180.0) / 360.0 * WORLD;
    let y = (1.0 - math::asinh(math::tan(lat)) / PI) / 2.0 * WORLD;
    grid_steps(x, y)
}

// The one rounding to the grid: nearest grid point per axis, ties to even; x clamped to 0..=2^32, y to 0..=2^32 - 16.
pub fn grid_point(x: f64, y: f64) -> WorldXY {
    grid_steps(x, y).into()
}

#[inline]
fn grid_steps(x: f64, y: f64) -> Pos {
    let step = f64::from(1u32 << GRID_SHIFT);
    let steps = |v: f64| (v / step).round_ties_even() as i64;
    [
        steps(x).clamp(0, i64::from(GRID_STEPS)) as u32,
        steps(y).clamp(0, i64::from(GRID_STEPS) - 1) as u32,
    ]
}

pub fn unproject(p: WorldXY) -> (f64, f64) {
    const WORLD: f64 = 4_294_967_296.0;
    let lon = p.x as f64 / WORLD * 360.0 - 180.0;
    let lat = math::atan(math::sinh(PI * (1.0 - 2.0 * f64::from(p.y) / WORLD)));
    (lon, lat.to_degrees())
}

// Along units per radian of great circle: 2^28 per full turn.
const ALONG_PER_RADIAN: f64 = (1u32 << 27) as f64 / PI;

// Great-circle length of a-b by haversine in along units (2π / 2^28 radians), nearest, ties to even; the same for (b, a).
pub fn along_steps(a: Pos, b: Pos) -> u32 {
    let (a, b) = (a.min(b), a.max(b));
    let at = |p: Pos| {
        let (lon, lat) = unproject(p.into());
        (lon.to_radians(), lat.to_radians())
    };
    let ((lon1, lat1), (lon2, lat2)) = (at(a), at(b));
    let (s_lat, s_lon) = (
        math::sin((lat2 - lat1) / 2.0),
        math::sin((lon2 - lon1) / 2.0),
    );
    let h = s_lat * s_lat + math::cos(lat1) * math::cos(lat2) * s_lon * s_lon;
    let radians = 2.0 * math::asin(h.sqrt().min(1.0));
    (radians * ALONG_PER_RADIAN).round_ties_even() as u32
}

// 62-bit Hilbert index of a position, the east edge read as the west edge.
pub fn tiebreak(p: Pos) -> u64 {
    let p = WorldXY::from(p).wrapped();
    Node {
        z: 31,
        x: (p.x >> 1) as u32,
        y: p.y >> 1,
    }
    .hilbert()
}

// Mercator's scale, 1 / cos(lat), at the position `tiebreak` indexes.
pub fn tiebreak_scale(tiebreak: u64) -> f64 {
    let y = Node::from_hilbert(31, tiebreak).y;
    math::cosh(PI * (1.0 - f64::from(y) / f64::from(1u32 << 30)))
}

// World units per pixel of a 256 px tile at zoom z.
pub fn world_per_px(z: u8) -> f64 {
    2f64.powi(24 - i32::from(z))
}

// Grid steps from a frame origin; never wrapped.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GridXY {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct GridRect {
    pub min_x: i32,
    pub min_y: i32,
    pub max_x: i32,
    pub max_y: i32,
}

// Origin of the working form in unwrapped world units, a grid point.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Frame {
    pub x: i64,
    pub y: i64,
}

impl Frame {
    // The frame that reads world copy k: a stored x lands at x + k * 2^32 in this frame.
    pub fn world_copy(self, k: i64) -> Frame {
        Frame {
            x: self.x - (k << 32),
            y: self.y,
        }
    }

    // (p - origin) >> GRID_SHIFT, no wrap.
    pub fn to_grid(&self, p: WorldXY) -> GridXY {
        GridXY {
            x: ((p.x as i64 - self.x) >> GRID_SHIFT) as i32,
            y: ((i64::from(p.y) - self.y) >> GRID_SHIFT) as i32,
        }
    }

    // The inverse of `to_grid` in this frame, no wrap: read a position back with the frame it was read with.
    pub fn to_world(&self, p: GridXY) -> WorldXY {
        WorldXY {
            x: (self.x + (i64::from(p.x) << GRID_SHIFT)) as u64,
            y: (self.y + (i64::from(p.y) << GRID_SHIFT)) as u32,
        }
    }

    // Outward: min rounds down, max rounds up to the grid.
    pub fn rect(&self, r: WorldRect) -> GridRect {
        const UP: i64 = (1 << GRID_SHIFT) - 1;
        GridRect {
            min_x: ((r.min_x - self.x) >> GRID_SHIFT) as i32,
            min_y: ((r.min_y - self.y) >> GRID_SHIFT) as i32,
            max_x: ((r.max_x - self.x + UP) >> GRID_SHIFT) as i32,
            max_y: ((r.max_y - self.y + UP) >> GRID_SHIFT) as i32,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tiebreak_scale_is_the_secant_of_latitude() {
        for (lon, lat) in [(2.35, 48.86), (-179.9, 60.0), (179.99, -70.0), (25.0, 0.0)] {
            let scale = tiebreak_scale(tiebreak(project_pos(lon, lat)));
            let want = 1.0 / lat.to_radians().cos();
            assert!(
                (scale / want - 1.0).abs() < 1e-6,
                "{lat}: {scale} vs {want}"
            );
        }
    }

    #[test]
    fn frame_round_trips_across_the_antimeridian() {
        let frame = Frame {
            x: (1 << 32) - 1600,
            y: 4800,
        };
        for x in [0u64, 16, 1600, 1 << 31, (1 << 32) - 16, 1 << 32] {
            let p = WorldXY { x, y: 4800 + 320 };
            for k in [0, 1, -1] {
                let at = frame.world_copy(k);
                assert_eq!(at.to_world(at.to_grid(p)), p, "x {x} copy {k}");
            }
        }
        let g = frame.world_copy(1).to_grid(WorldXY { x: 16, y: 4800 });
        assert_eq!(g, GridXY { x: 101, y: 0 });
    }

    #[test]
    fn project_round_trips_on_the_grid() {
        for (lon, lat) in [(2.35, 48.85), (-180.0, 0.0), (179.99, -60.0), (29.0, 41.0)] {
            let p = project(lon, lat);
            let (lo, la) = unproject(p);
            assert_eq!(project(lo, la), p);
            assert_eq!((p.x & 15, p.y & 15), (0, 0));
        }
        assert_eq!(project(-180.0, 0.0).x, 0);
        assert_eq!(project(180.0, 0.0).x, 1 << 32);
    }
}
