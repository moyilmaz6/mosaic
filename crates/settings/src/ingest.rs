use std::collections::BTreeMap;
use std::path::Path;

use kiln_core::{DatasetId, GeomKind};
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
        Self::load_with(path, |_| Ok(()))
    }

    // As `load`, then `check`, whose message is reported as an invalid setting.
    pub fn load_with(
        path: Option<&Path>,
        check: impl FnOnce(&IngestSettings) -> Result<(), String>,
    ) -> Result<IngestSettings, SettingsError> {
        let (origin, text) = crate::read_text(path, Self::DEFAULT_TOML)?;
        crate::parse(&origin, &text, |s: &IngestSettings| {
            crate::validate::ingest(s)?;
            check(s)
        })
    }

    // The settings as validated and serialized in field, dataset and attribute order, free of comments and layout.
    pub fn canonical(&self) -> String {
        toml::to_string(self).expect("ingest settings serialize to TOML")
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoreSettings {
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
    pub stroke_join_level: u8,
    pub stroke_max_deflection_deg: f64,
    pub shared_stretches: Vec<DatasetId>,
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
    // A kiln expression over `class` and `subtype`; only rows where it is true are ingested.
    #[serde(default, rename = "where", skip_serializing_if = "Option::is_none")]
    pub filter: Option<String>,
    // Polygon datasets only: also store one label point per feature, as dataset `<type>.polygon.label`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub label: bool,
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
