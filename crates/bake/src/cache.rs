#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use kiln_core::Node;
use kiln_store::Store;

use crate::LayerZoomRule;

// First 16 bytes of blake3("kiln-unit/1", build id, rule hash, then per cell read: world copy, content hash).
pub fn unit_key(build: &[u8; 32], store: &Store, rule: &LayerZoomRule, tile: Node) -> [u8; 16] {
    todo!()
}
