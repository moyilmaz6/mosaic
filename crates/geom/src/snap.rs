#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use kiln_core::{Frame, GridXY, Node};

use crate::Rings;

// Frame grid steps -> the tile extent grid of `tile`, world-aligned; drops what collapses.
pub fn snap(rings: &mut Rings, tile: Node, frame: Frame, extent: u32) {
    todo!()
}

// The same coordinate mapping for lines and points; removes nothing.
pub fn snap_xy(xy: &mut [GridXY], tile: Node, frame: Frame, extent: u32) {
    todo!()
}
