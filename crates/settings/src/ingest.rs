use std::collections::BTreeMap;
use std::path::Path;

use kiln_core::{ClassKey, DatasetId, GeomKind};
use serde::{Deserialize, Serialize};

use crate::SettingsError;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IngestSettings {
    pub store: StoreSettings,
    pub limits: Limits,
    // A dataset absent here is not ingested.
    #[serde(rename = "dataset")]
    pub datasets: BTreeMap<DatasetId, DatasetSettings>,
}

impl IngestSettings {
    pub const DEFAULT_TOML: &'static str = include_str!("../defaults/ingest.toml");

    // The file at `path` replaces the embedded default as a whole.
    pub fn load(path: Option<&Path>) -> Result<IngestSettings, SettingsError> {
        let (origin, text) = crate::read_text(path, Self::DEFAULT_TOML)?;
        crate::parse(&origin, &text, crate::validate::ingest)
    }

    // The u8 code of a dataset: its rank among the enabled datasets, as in the manifest.
    pub fn dataset_code(&self, ds: DatasetId) -> Option<u8> {
        self.datasets
            .keys()
            .position(|d| *d == ds)
            .and_then(|i| u8::try_from(i).ok())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoreSettings {
    pub low_levels: u8,
    // Compressed input bytes per store shard; a fixed setting, so store bytes never depend on resources.
    pub shard_bytes: u64,
}

// Part of the map; copied into the store manifest.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Limits {
    pub max_zoom: u8,
    pub finest_tolerance_px: f64,
    pub size_floor_px: f64,
    pub point_quota: u32,
    pub point_grid_px: f64,
    pub thinning_ceiling: u8,
    pub stroke_join_level: u8,
    pub stroke_max_deflection_deg: f64,
    pub shared_stretches: Vec<DatasetId>,
    // Key = dataset[.subtype[.class]].
    #[serde(default)]
    pub earliest_zoom: BTreeMap<String, u8>,
    #[serde(default)]
    pub point_rank: BTreeMap<DatasetId, Vec<String>>,
}

impl Limits {
    // Most specific key wins; a missing key means 0.
    pub fn earliest_zoom_for(&self, ds: DatasetId, class: &ClassKey) -> u8 {
        let dataset = ds.to_string();
        let mut keys = vec![dataset.clone()];
        if let Some(subtype) = &class.subtype {
            let with_subtype = format!("{dataset}.{subtype}");
            if let Some(class) = &class.class {
                keys.push(format!("{with_subtype}.{class}"));
            }
            keys.insert(1, with_subtype);
        }
        keys.iter()
            .rev()
            .find_map(|k| self.earliest_zoom.get(k).copied())
            .unwrap_or(0)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DatasetSettings {
    // Points and polygons: one value per feature row. Lines: whole-segment tuple fields.
    pub attributes: Vec<AttributeSpec>,
    // Line datasets only: values along the segment, tuple fields.
    #[serde(default)]
    pub range_attributes: Vec<AttributeSpec>,
    // A string column read as the class in place of `class`, e.g. "taxonomy.primary".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class_from: Option<String>,
}

impl DatasetSettings {
    // Line datasets: `attributes` then `range_attributes`, one field each. Other kinds have none.
    pub fn tuple_fields(&self, kind: GeomKind) -> Vec<(String, AttrKind)> {
        if kind != GeomKind::Line {
            return Vec::new();
        }
        self.attributes
            .iter()
            .chain(&self.range_attributes)
            .map(|spec| (spec.path.clone(), spec.kind))
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttributeSpec {
    // Dotted path into the source row, e.g. "names.primary".
    pub path: String,
    pub kind: AttrKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AttrKind {
    Bool,
    Int,
    Float,
    String,
    StringList,
    StringMap,
    Flags,
    RulesInt,
    RulesString,
}

impl AttrKind {
    // The kind a value is stored as: a rule resolves to its value on a stretch, flags to a list.
    #[inline]
    pub fn stored(self) -> AttrKind {
        match self {
            AttrKind::RulesInt => AttrKind::Int,
            AttrKind::RulesString => AttrKind::String,
            AttrKind::Flags => AttrKind::StringList,
            k => k,
        }
    }
}
