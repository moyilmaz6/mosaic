use kiln_core::{Node, StableHash};
use kiln_store::Store;

use crate::LayerZoomRule;
use crate::read::{CellRead, read_set};

// First 16 bytes of blake3("kiln-unit/1", build id, rule hash, then per cell read: world copy, content hash).
pub fn unit_key(build: &[u8; 32], store: &Store, rule: &LayerZoomRule, tile: Node) -> [u8; 16] {
    let mut reads = Vec::new();
    read_set(store, rule, tile, &mut reads);
    key_of(&key_prefix(build, rule), store, &reads).0
}

// The part of every key of one rule that does not depend on the tile.
pub(crate) fn key_prefix(build: &[u8; 32], rule: &LayerZoomRule) -> blake3::Hasher {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"kiln-unit/1");
    hasher.update(build);
    rule.stable_hash(&mut hasher);
    hasher
}

// The key of a unit with these reads, and whether any cell is read (none: the unit is empty).
pub(crate) fn key_of(
    prefix: &blake3::Hasher,
    store: &Store,
    reads: &[CellRead],
) -> ([u8; 16], bool) {
    let mut hasher = prefix.clone();
    let mut any = false;
    for read in reads {
        for cell in store.cells(&read.cells) {
            hasher.update(&read.copy.to_le_bytes());
            hasher.update(&cell.hash.to_le_bytes());
            any = true;
        }
    }
    let mut key = [0; 16];
    key.copy_from_slice(&hasher.finalize().as_bytes()[..16]);
    (key, any)
}
