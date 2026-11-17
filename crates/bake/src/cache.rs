use kiln_core::{Node, StableHash};
use kiln_store::Store;

use crate::LayerZoomRule;
use crate::read::read_set;

// First 16 bytes of blake3("kiln-unit/1", build id, rule hash, then per cell read: world copy, content hash).
pub fn unit_key(build: &[u8; 32], store: &Store, rule: &LayerZoomRule, tile: Node) -> [u8; 16] {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"kiln-unit/1");
    hasher.update(build);
    rule.stable_hash(&mut hasher);
    let mut reads = Vec::new();
    read_set(store, rule, tile, &mut reads);
    for read in &reads {
        for cell in store.cells(&read.cells) {
            hasher.update(&read.copy.to_le_bytes());
            hasher.update(&cell.hash.to_le_bytes());
        }
    }
    let mut key = [0; 16];
    key.copy_from_slice(&hasher.finalize().as_bytes()[..16]);
    key
}
