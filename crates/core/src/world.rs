#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

// One grid step = 16 world units: 2^15 steps per z13 cell, 2^28 across the world.
pub const GRID_SHIFT: u32 = 4;

// 2^32 units across the world, y down; every stored position is a grid point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WorldXY {
    pub x: u32,
    pub y: u32,
}

// Unwrapped world units: x may lie outside 0..2^32 (another world copy).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WorldRect {
    pub min_x: i64,
    pub min_y: i64,
    pub max_x: i64,
    pub max_y: i64,
}

// Web Mercator, latitude clamped, then `grid_point`.
pub fn project(lon: f64, lat: f64) -> WorldXY {
    todo!()
}

// The one rounding to the grid: nearest grid point per axis, ties to even; x wraps, y clamped to 0..=2^32 - 16.
pub fn grid_point(x: f64, y: f64) -> WorldXY {
    todo!()
}

pub fn unproject(p: WorldXY) -> (f64, f64) {
    todo!()
}

// World units per pixel of a 256 px tile at zoom z.
pub fn world_per_px(z: u8) -> f64 {
    todo!()
}

pub fn wrap_x(x: i64) -> u32 {
    todo!()
}

// Grid steps from a frame origin; never wrapped.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GridXY {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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
        todo!()
    }

    // Wraps x into the world.
    pub fn to_world(&self, p: GridXY) -> WorldXY {
        todo!()
    }

    pub fn rect(&self, r: WorldRect) -> GridRect {
        todo!()
    }
}
