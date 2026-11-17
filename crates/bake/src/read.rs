#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use kiln_core::{Node, WorldRect};
use kiln_store::{CellRange, Store};

use crate::LayerZoomRule;

// Tile + buffer + tolerance in unwrapped world units: x may extend past the world edge, y is clamped.
pub fn read_region(rule: &LayerZoomRule, tile: Node) -> WorldRect {
    todo!()
}

// Tile + buffer in unwrapped world units, half-open: the square the unit clips to.
pub fn clip_rect(rule: &LayerZoomRule, tile: Node) -> WorldRect {
    todo!()
}

// One read of the unit: a cell range and the world copy it is read at (Frame::world_copy).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CellRead {
    pub cells: CellRange,
    pub copy: i64,
}

// The reads of a unit (read region per world copy, then interior-holding ancestors), in
// (copy, level, hilbert, dataset) order; every read has the unit's read level.
pub(crate) fn read_set(store: &Store, rule: &LayerZoomRule, tile: Node, out: &mut Vec<CellRead>) {
    todo!()
}
