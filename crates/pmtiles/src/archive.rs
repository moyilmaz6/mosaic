#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use std::path::Path;

use crate::Result;
use crate::keys::KeyFile;

// An archive and its key file, memory-mapped; the cache of the next bake and what kiln-check reads.
pub struct Archive {
    keys: KeyFile,
    metadata: serde_json::Map<String, serde_json::Value>,
}

impl Archive {
    pub fn open(path: &Path) -> Result<Archive> {
        todo!()
    }

    // The unit's key and bytes, or None when it has no key row.
    pub fn unit(&self, tile_id: u64, layer: &str) -> Option<(&[u8; 16], &[u8])> {
        todo!()
    }

    // Every stored tile as (first tile id, run length, bytes), in TileID order.
    pub fn tiles(&self) -> impl Iterator<Item = (u64, u64, &[u8])> + '_ {
        std::iter::from_fn(|| todo!())
    }

    pub fn tile(&self, tile_id: u64) -> Option<&[u8]> {
        todo!()
    }

    // The metadata JSON object.
    pub fn metadata(&self) -> &serde_json::Map<String, serde_json::Value> {
        &self.metadata
    }
}
