#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use kiln_core::report::Counters;
use kiln_core::{GeomKind, GersId, GridXY, Node};
use kiln_geom::{Lines, RingGroups, Rings};
use kiln_mlt::LayerColumns;
use kiln_store::Store;

use crate::{LayerZoomRule, Scratch};

#[derive(Clone, Debug, PartialEq)]
pub enum Unit {
    Empty,
    // Geometry is exactly the tile square.
    Fill(LayerColumns),
    Data(LayerColumns),
}

// One layer of one tile: select, assemble, clip, snap, merge or spans or label grid, order.
pub fn compute_unit(
    store: &Store,
    rule: &LayerZoomRule,
    tile: Node,
    scratch: &mut Scratch,
) -> (Unit, Counters) {
    todo!()
}

// For kiln-check: a unit's geometry after clip and snap, before merge, spans or label grid.
#[derive(Clone, Debug)]
pub struct UnitInspect {
    pub kind: GeomKind,
    // Feature ids (stroke ids for lines), index-parallel with rings.features, lines.features or points.
    pub ids: Vec<GersId>,
    pub rings: Rings,
    pub lines: Lines,
    pub points: Vec<GridXY>,
    // Polygon layers: the groups handed to merge or repair.
    pub groups: RingGroups,
}

pub fn inspect_unit(
    store: &Store,
    rule: &LayerZoomRule,
    tile: Node,
    scratch: &mut Scratch,
    out: &mut UnitInspect,
) -> Counters {
    todo!()
}
