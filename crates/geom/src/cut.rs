#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use kiln_core::KeepZoom;

use crate::{PartGeom, PieceSink};

// Pieces of one part per cell of level `grid`, with staircases; adds and moves no vertex. Appends.
// A cell a segment crosses with neither end inside gets a piece with no inside vertex.
pub fn cut(part: &PartGeom, keep: &[KeepZoom], grid: u8, out: &mut PieceSink) {
    todo!()
}
