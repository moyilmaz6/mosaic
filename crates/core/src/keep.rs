use kiln_math as math;
use serde::{Deserialize, Serialize};

// How ingest picks the vertices kept at each zoom: Douglas-Peucker or Visvalingam-Whyatt.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Simplify {
    #[default]
    Dp,
    Vw,
}

impl Simplify {
    pub fn is_dp(&self) -> bool {
        *self == Simplify::Dp
    }
}

// Zoom in 1/16 steps, signed: a part can be present from below zoom 0.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, bytemuck::Pod, bytemuck::Zeroable,
)]
#[repr(transparent)]
pub struct KeepZoom(pub i16);

impl KeepZoom {
    pub const NEVER: KeepZoom = KeepZoom(i16::MAX);
    // Finite values are clamped to MIN..=MAX (zoom -32.0 ..= 31.9375).
    pub const MIN: KeepZoom = KeepZoom(-32 * 16);
    pub const MAX: KeepZoom = KeepZoom(32 * 16 - 1);
    // Fixed pins (junctions, line ends) are MIN; the vertices a ring's own rule pins are ANCHOR; both show at every threshold.
    pub const ANCHOR: KeepZoom = KeepZoom(Self::MIN.0 + 1);

    // Ceil to the 1/16 grid, clamped to MIN..=MAX.
    #[inline]
    pub fn from_zoom(z: f64) -> KeepZoom {
        let steps = (z * 16.0)
            .ceil()
            .clamp(f64::from(Self::MIN.0), f64::from(Self::MAX.0));
        KeepZoom(steps as i16)
    }

    // floor16(z - log2(factor)), may be negative; factor = profile value / limit value, >= 1.
    pub fn threshold(z: u8, factor: f64) -> KeepZoom {
        let steps = ((f64::from(z) - math::log2(factor)) * 16.0)
            .floor()
            .clamp(f64::from(Self::MIN.0), f64::from(Self::MAX.0));
        KeepZoom(steps as i16)
    }

    // First zoom at which a ring of planar `area` (world units^2) reaches floor_px^2 square pixels.
    pub fn from_area(area: f64, floor_px: f64) -> KeepZoom {
        if area.is_nan() || area <= 0.0 {
            return KeepZoom::NEVER;
        }
        Self::from_zoom(24.0 - math::log2(area.sqrt() / floor_px))
    }

    // First zoom at which a line of planar `length` (world units) reaches floor_px pixels.
    pub fn from_length(length: f64, floor_px: f64) -> KeepZoom {
        if length.is_nan() || length <= 0.0 {
            return KeepZoom::NEVER;
        }
        Self::from_zoom(24.0 - math::log2(length / floor_px))
    }

    // The presence rule: present at threshold t when self <= t.
    #[inline]
    pub fn present(self, t: KeepZoom) -> bool {
        self <= t
    }
}
