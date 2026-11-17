#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use kiln_core::{GridRect, GridXY};

use crate::{Lines, PiecesInRegion, Rings};

// Appends one feature: the input clipped to `rect` and closed along it by ring direction.
pub fn clip_close(input: &PiecesInRegion, rect: GridRect, out: &mut Rings) {
    todo!()
}

// Clips one line to `rect`, with the same crossing rule. Appends its pieces as lines of one feature.
pub fn clip_lines(xy: &[GridXY], rect: GridRect, out: &mut Lines) {
    todo!()
}
