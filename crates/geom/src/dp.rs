#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use kiln_core::{KeepZoom, WorldXY};

// Appends one keep-zoom per vertex; anchors keep 0, stretches canonical, no anchors on a ring = ring rule.
pub fn dp_keep(
    xy: &[WorldXY],
    closed: bool,
    anchors: &[u32],
    finest_tol_px: f64,
    out: &mut Vec<KeepZoom>,
) {
    todo!()
}
