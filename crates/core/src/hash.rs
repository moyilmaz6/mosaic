// Canonical hash input; field order fixed.
pub trait StableHash {
    fn stable_hash(&self, h: &mut blake3::Hasher);
}
