#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use kiln_core::Node;

use crate::PolygonGeom;

// Maximal nodes at levels <= max_level wholly inside the polygon, on its stored geometry. Appends.
pub fn interior_nodes(polygon: &PolygonGeom, max_level: u8, out: &mut Vec<Node>) {
    todo!()
}
