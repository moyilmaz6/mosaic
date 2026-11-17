#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

// Zoom in 1/16 steps, signed: a part can be present from below zoom 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct KeepZoom(pub i16);

impl KeepZoom {
    pub const NEVER: KeepZoom = KeepZoom(i16::MAX);
    // Finite values are clamped to MIN..=MAX (zoom -32.0 ..= 31.9375).
    pub const MIN: KeepZoom = KeepZoom(-32 * 16);
    pub const MAX: KeepZoom = KeepZoom(32 * 16 - 1);

    // Ceil to the 1/16 grid, clamped to MIN..=MAX.
    pub fn from_zoom(z: f64) -> KeepZoom {
        todo!()
    }

    // floor16(z - log2(factor)), may be negative; factor = profile value / limit value, >= 1.
    pub fn threshold(z: u8, factor: f64) -> KeepZoom {
        todo!()
    }

    // First zoom at which a ring of planar `area` (world units^2) reaches floor_px^2 square pixels.
    pub fn from_area(area: f64, floor_px: f64) -> KeepZoom {
        todo!()
    }

    // First zoom at which a line of planar `length` (world units) reaches floor_px pixels.
    pub fn from_length(length: f64, floor_px: f64) -> KeepZoom {
        todo!()
    }

    // The presence rule: present at threshold t when self <= t.
    pub fn present(self, t: KeepZoom) -> bool {
        self <= t
    }
}
