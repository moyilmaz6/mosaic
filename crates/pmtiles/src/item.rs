#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use std::path::{Path, PathBuf};

use kiln_core::{ItemId, Node};

use crate::{Result, UnitBytes};

// One item's output for one zoom: <work>/z<zz>/<item>.{data,entries,keys,fills}; `.entries` last.
pub struct ItemWriter {
    dir: PathBuf,
    item: ItemId,
    zoom: u8,
}

impl ItemWriter {
    pub fn create(work: &Path, item: ItemId, zoom: u8) -> Result<ItemWriter> {
        todo!()
    }

    // Tiles in TileID order; `units` in layer order. A tile with no units is not written.
    pub fn push(&mut self, tile: Node, units: &[UnitBytes]) -> Result<()> {
        todo!()
    }

    // Every tile under `node` at zoom `z` is this same tile.
    pub fn push_run(&mut self, node: Node, z: u8, units: &[UnitBytes]) -> Result<()> {
        todo!()
    }

    pub fn finish(self) -> Result<()> {
        todo!()
    }

    // True when the item's `.entries` file exists, i.e. the item is done.
    pub fn is_done(work: &Path, item: ItemId, zoom: u8) -> bool {
        todo!()
    }
}
