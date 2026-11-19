use std::collections::BTreeMap;
use std::path::Path;

use kiln_core::DatasetId;
use serde::Deserialize;

use crate::SettingsError;

// [threshold, zoom] pairs.
pub type ZoomSteps = Vec<(f64, u8)>;

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub name: String,
    pub attribution: String,
    pub extent: u32,
    pub max_zoom: u8,
    // Passed into the PMTiles metadata JSON as is.
    #[serde(default)]
    pub metadata: toml::Table,
    // Array order = layer order in every tile.
    #[serde(rename = "layer")]
    pub layers: Vec<Layer>,
}

impl Profile {
    pub const DEFAULT_TOML: &'static str = include_str!("../defaults/profile.toml");

    // The file at `path` replaces the embedded default as a whole.
    pub fn load(path: Option<&Path>) -> Result<Profile, SettingsError> {
        let (origin, text) = crate::read_text(path, Self::DEFAULT_TOML)?;
        crate::parse(&origin, &text, crate::validate::profile)
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Layer {
    pub name: String,
    pub datasets: Vec<DatasetId>,
    pub min_zoom: u8,
    pub max_zoom: u8,
    pub buffer_px: f64,
    pub tolerance_px: f64,
    #[serde(default, deserialize_with = "zoom_map")]
    pub tolerance_px_at: BTreeMap<u8, f64>,
    pub min_size_px: f64,
    #[serde(default, deserialize_with = "zoom_map")]
    pub min_size_px_at: BTreeMap<u8, f64>,
    // Polygon layers: union shapes whose output attributes are all equal; false = repair only.
    #[serde(default)]
    pub merge: bool,
    // Point and unmerged polygon layers: each tile feature carries a 53-bit id mixed from its GERS id.
    #[serde(default)]
    pub feature_ids: bool,
    // Attribute names or "$class_order"; tiebreak always last.
    #[serde(default)]
    pub sort_by: Vec<String>,
    #[serde(default)]
    pub label_grid: Option<LabelGrid>,
    // First match wins; unmatched features are dropped.
    #[serde(default, rename = "class")]
    pub classes: Vec<ClassRule>,
    #[serde(default, rename = "attribute")]
    pub attributes: Vec<AttributeRule>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LabelGrid {
    pub size_px: f64,
    pub limit: u32,
    pub max_zoom: u8,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClassRule {
    #[serde(default)]
    pub subtype: Option<String>,
    #[serde(default)]
    pub class: Option<String>,
    #[serde(default, rename = "match")]
    pub matches: Option<AttrMatch>,
    // Value of the output `class` attribute.
    pub out: String,
    // None = the layer's min_zoom.
    #[serde(default)]
    pub min_zoom: Option<u8>,
    #[serde(default)]
    pub min_zoom_by: Option<ZoomBy>,
    #[serde(default)]
    pub min_zoom_by_area: ZoomSteps,
    // Keep only features whose area in m2 lies in [min, max].
    #[serde(default)]
    pub area_m2: Option<(f64, f64)>,
    // Output attributes that must be non-null.
    #[serde(default)]
    pub require: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttrMatch {
    pub attr: String,
    #[serde(rename = "in")]
    pub values: Vec<Scalar>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZoomBy {
    pub attr: String,
    pub steps: ZoomSteps,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttributeRule {
    pub name: String,
    // A store path, or "fn:<name>" for Rust logic in kiln_bake::functions.
    pub from: String,
    #[serde(default)]
    pub min_zoom: Option<u8>,
    #[serde(default)]
    pub min_zoom_by_area: ZoomSteps,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Scalar {
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
}

// TOML keys are strings; zoom maps are written { "15" = 0.1 }.
fn zoom_map<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeMap<u8, f64>, D::Error> {
    let raw = BTreeMap::<String, f64>::deserialize(d)?;
    raw.into_iter()
        .map(|(k, v)| {
            k.parse::<u8>()
                .map(|z| (z, v))
                .map_err(|_| serde::de::Error::custom(format!("zoom key {k:?} is not a zoom")))
        })
        .collect()
}
