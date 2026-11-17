#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use crate::world::WorldRect;

pub const BASE_LEVEL: u8 = 13;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Node {
    pub z: u8,
    pub x: u32,
    pub y: u32,
}

impl Node {
    pub fn root() -> Node {
        Node { z: 0, x: 0, y: 0 }
    }

    // Index along the Hilbert curve at zoom z (= PMTiles order).
    pub fn hilbert(self) -> u64 {
        todo!()
    }

    pub fn from_hilbert(z: u8, h: u64) -> Node {
        todo!()
    }

    // PMTiles v3 TileID.
    pub fn tile_id(self) -> u64 {
        todo!()
    }

    pub fn from_tile_id(id: u64) -> Node {
        todo!()
    }

    pub fn parent(self) -> Option<Node> {
        todo!()
    }

    // In Hilbert order.
    pub fn children(self) -> [Node; 4] {
        todo!()
    }

    pub fn ancestor(self, z: u8) -> Node {
        todo!()
    }

    pub fn rect(self) -> WorldRect {
        todo!()
    }
}

// A work item: every tile under `node` from `start_zoom` to `end_zoom`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ItemId {
    pub node: Node,
    pub start_zoom: u8,
    pub end_zoom: u8,
}
