#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use kiln_core::{ClassCode, DatasetId, GeomKind, KeepZoom, StableHash};
use kiln_settings::Profile;
use kiln_store::Manifest;

// The effective rule of one (layer, zoom), limits applied. Fields beyond these are package I's.
pub struct LayerZoomRule {
    // Index in profile layer order.
    pub(crate) layer: u16,
    pub(crate) zoom: u8,
    pub(crate) kind: GeomKind,
    // One entry per layer dataset, in DatasetId order.
    pub(crate) select: Vec<DatasetSelect>,
    // Polygon layers: `merge::merge` when true, `merge::repair` otherwise.
    pub(crate) merge: bool,
}

pub(crate) struct DatasetSelect {
    pub ds: DatasetId,
    // Sorted class codes the rule takes from this dataset.
    pub classes: Vec<ClassCode>,
}

impl LayerZoomRule {
    // Parts present at this (layer, zoom) have part.keep <= this (PLAN 2.6, effective thresholds).
    pub fn part_threshold(&self) -> KeepZoom {
        todo!()
    }

    // Vertices present at this (layer, zoom) have keep <= this (PLAN 2.6, effective thresholds).
    pub fn vertex_threshold(&self) -> KeepZoom {
        todo!()
    }
}

impl StableHash for LayerZoomRule {
    fn stable_hash(&self, h: &mut blake3::Hasher) {
        todo!()
    }
}

pub struct RuleSet {
    names: Vec<String>,
    // by_layer[layer][zoom]; None where the layer is not in the tile.
    by_layer: Vec<Vec<Option<LayerZoomRule>>>,
}

impl RuleSet {
    pub fn build(profile: &Profile, manifest: &Manifest) -> Result<RuleSet, LimitError> {
        todo!()
    }

    pub fn rule(&self, layer: usize, z: u8) -> Option<&LayerZoomRule> {
        self.by_layer.get(layer)?.get(usize::from(z))?.as_ref()
    }

    pub fn layer_count(&self) -> usize {
        self.names.len()
    }

    pub fn layer_name(&self, layer: usize) -> &str {
        &self.names[layer]
    }
}

#[derive(Debug, thiserror::Error)]
pub enum LimitError {
    // A limit the profile asks to go below: the key to change and the value it needs.
    #[error("layer {layer}: needs {key} = {needed} in the ingest settings ({reason})")]
    Limit {
        layer: String,
        key: String,
        needed: String,
        reason: String,
    },
    #[error("layer {layer}: attribute {path} is absent from the store")]
    Absent { layer: String, path: String },
    #[error("layer {layer}: {message}")]
    Profile { layer: String, message: String },
}
