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

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::Path;

    use kiln_core::report::Run;
    use kiln_core::{ClassCode, ClassKey, DatasetId, GeomKind, GersId, KeepZoom, OvertureType};
    use kiln_core::{GRID_SHIFT, WorldXY};
    use kiln_settings::{IngestSettings, Profile};
    use kiln_store::{
        CellKey, DatasetBase, Extent, FeatureIn, ManifestBase, PartRole, PartRow, PieceIn,
        StoreWriter,
    };

    use super::*;
    use crate::RuleSet;

    const WATER: DatasetId = DatasetId {
        ty: OvertureType::Water,
        kind: GeomKind::Polygon,
    };

    // `bump` shifts one vertex of the cell at (x, y); the store holds a cell at each of two places.
    fn write_store(dir: &Path, bump: Option<(u32, u32)>) -> Store {
        let settings = IngestSettings::load(None).expect("default settings");
        let datasets: BTreeMap<_, _> = settings
            .datasets
            .iter()
            .map(|(&id, d)| {
                let base = DatasetBase {
                    classes: vec![ClassKey {
                        subtype: Some("lake".to_owned()),
                        class: None,
                    }],
                    attributes: d.attributes.clone(),
                    range_attributes: d.range_attributes.clone(),
                    absent: Vec::new(),
                };
                (id, base)
            })
            .collect();
        let attrs = datasets[&WATER].attributes.len();
        let base = ManifestBase {
            release: "test".to_owned(),
            extent: Extent::Planet,
            low_levels: settings.store.low_levels,
            limits: settings.limits,
            cut_of: None,
            sources: Vec::new(),
            datasets,
        };
        let mut writer = StoreWriter::create(dir, base).expect("create");
        let mut cells = [(4096, 4096), (100, 100)].map(|(x, y)| Node { z: 13, x, y });
        cells.sort_by_key(|n| n.hilbert());
        for node in cells {
            let feature = writer.feature(
                WATER,
                &FeatureIn {
                    id: GersId(u128::from(node.x)),
                    class: ClassCode(0),
                    tiebreak: u64::from(node.x),
                    area_m2: 1.0,
                    length_m: 0.0,
                    parts: vec![PartRow {
                        keep: KeepZoom::MIN,
                        role: PartRole::Outer,
                        polygon: 0,
                        size: 1.0,
                    }],
                    ranges: Vec::new(),
                    attrs: vec![None; attrs],
                },
            );
            let min = node.rect();
            let step = 1i64 << GRID_SHIFT;
            let shift = u32::from(bump == Some((node.x, node.y)));
            let xy: Vec<WorldXY> = [(100, 100), (900, 100), (900, 900), (100, 900 + shift)]
                .iter()
                .map(|&(x, y)| WorldXY {
                    x: (min.min_x + x * step) as u64,
                    y: (min.min_y + i64::from(y) * step) as u32,
                })
                .collect();
            let piece = PieceIn {
                feature,
                part: 0,
                class: ClassCode(0),
                offset: 0,
                left: 0,
                right: 0,
                xy: 0..4,
            };
            let key = CellKey {
                read_level: 13,
                node,
                ds: WATER,
            };
            writer.cell(key, &[piece], &xy, &[KeepZoom::MIN; 4], &[], &[]);
        }
        writer
            .finish(&mut Run::new("test", [0; 32]))
            .expect("finish");
        Store::open(dir).expect("open")
    }

    // A stale tile served from the cache would be silent.
    #[test]
    fn the_unit_key_follows_the_hash_of_the_cells_it_reads() {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let dir =
            std::env::temp_dir().join(format!("kiln-test-key-{}-{nanos}", std::process::id()));
        let tile = Node {
            z: 13,
            x: 4096,
            y: 4096,
        };
        let profile = Profile::load(None).expect("default profile");
        let water = profile
            .layers
            .iter()
            .position(|l| l.name == "water")
            .expect("water layer");
        let keys: Vec<[u8; 16]> = [None, None, Some((4096, 4096)), Some((100, 100))]
            .iter()
            .enumerate()
            .map(|(i, &bump)| {
                let store = write_store(&dir.join(i.to_string()), bump);
                let rules = RuleSet::build(&profile, store.manifest()).expect("rules");
                let rule = rules.rule(water, 13).expect("water rule at 13");
                unit_key(&[9; 32], &store, rule, tile)
            })
            .collect();
        std::fs::remove_dir_all(&dir).expect("cleanup");
        assert_eq!(keys[0], keys[1], "the same cells give the same key");
        assert_ne!(keys[0], keys[2], "a cell under the tile changed");
        assert_eq!(keys[0], keys[3], "a cell outside the read region changed");
    }
}
