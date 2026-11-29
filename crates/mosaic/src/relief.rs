pub(crate) const DEPTH_HALF_M: f32 = 700.0;
pub(crate) const RELIEF_FLAT_ZOOM: f32 = 12.0;
pub(crate) const SEABED_SHADE: f32 = 0.35;
const EXAGGERATION_STEP: f32 = 0.5;

const F16_MAX: u32 = 65_504;

// A relief tile's heights as `R16Float` texels over its lowest height, and that height.
pub(crate) fn texels(heights: &[i16]) -> (Vec<u16>, f32) {
    let base = heights.iter().copied().min().unwrap_or(0);
    let texels = heights
        .iter()
        .map(|&h| f16_of((i32::from(h) - i32::from(base)) as u32))
        .collect();
    (texels, f32::from(base))
}

// The exaggeration at a camera zoom: 2^EXAGGERATION_STEP per zoom out from `RELIEF_FLAT_ZOOM`, 1 from it on.
pub(crate) fn exaggeration(zoom: f32) -> f32 {
    ((RELIEF_FLAT_ZOOM - zoom).max(0.0) * EXAGGERATION_STEP).exp2()
}

fn f16_of(v: u32) -> u16 {
    let v = v.min(F16_MAX);
    if v == 0 {
        return 0;
    }
    let e = 31 - v.leading_zeros();
    let mut mantissa = match e.checked_sub(10) {
        None => v << (10 - e),
        Some(0) => v,
        Some(shift) => {
            let kept = v >> shift;
            let rest = v & ((1 << shift) - 1);
            let half = 1 << (shift - 1);
            kept + u32::from(rest > half || (rest == half && kept & 1 == 1))
        }
    };
    let mut e = e + 15;
    if mantissa == 2048 {
        mantissa = 1024;
        e += 1;
    }
    ((e << 10) | (mantissa - 1024)) as u16
}
