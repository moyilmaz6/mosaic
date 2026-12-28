use kiln_math as math;
use serde::{Deserialize, Serialize};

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

// Zoom in 1/16 steps.
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, bytemuck::Pod, bytemuck::Zeroable,
)]
#[repr(transparent)]
pub struct KeepZoom(pub i16);

impl KeepZoom {
    pub const NEVER: KeepZoom = KeepZoom(i16::MAX);
    pub const MIN: KeepZoom = KeepZoom(-32 * 16);
    pub const MAX: KeepZoom = KeepZoom(32 * 16 - 1);
    pub const ANCHOR: KeepZoom = KeepZoom(Self::MIN.0 + 1);

    #[inline]
    pub fn from_zoom(z: f64) -> KeepZoom {
        let steps = (z * 16.0)
            .ceil()
            .clamp(f64::from(Self::MIN.0), f64::from(Self::MAX.0));
        KeepZoom(steps as i16)
    }

    pub fn threshold(z: u8, factor: f64) -> KeepZoom {
        let steps = ((f64::from(z) - math::log2(factor)) * 16.0)
            .floor()
            .clamp(f64::from(Self::MIN.0), f64::from(Self::MAX.0));
        KeepZoom(steps as i16)
    }

    pub fn from_area(area: f64, floor_px: f64) -> KeepZoom {
        if area.is_nan() || area <= 0.0 {
            return KeepZoom::NEVER;
        }
        Self::from_zoom(24.0 - math::log2(area.sqrt() / floor_px))
    }

    pub fn from_length(length: f64, floor_px: f64) -> KeepZoom {
        if length.is_nan() || length <= 0.0 {
            return KeepZoom::NEVER;
        }
        Self::from_zoom(24.0 - math::log2(length / floor_px))
    }

    #[inline]
    pub fn present(self, t: KeepZoom) -> bool {
        self <= t
    }
}
