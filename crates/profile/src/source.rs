use std::collections::BTreeMap;
use std::fmt;

use kiln_core::DatasetId;
use serde::de::{MapAccess, Visitor};
use serde::{Deserialize, Deserializer};

// A profile as written; expressions are source strings, checked by `Profile::compile`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub name: String,
    pub attribution: String,
    pub extent: u32,
    pub max_zoom: u8,
    // Passed into the PMTiles metadata JSON as is.
    #[serde(default)]
    pub metadata: toml::Table,
    // Lookup tables by name, each keyed by string.
    #[serde(default)]
    pub tables: BTreeMap<String, BTreeMap<String, Scalar>>,
    // Array order = layer order in every tile.
    #[serde(rename = "layer")]
    pub layers: Vec<LayerSource>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayerSource {
    pub name: String,
    #[serde(deserialize_with = "one_or_many")]
    pub from: Vec<DatasetId>,
    pub min_zoom: u8,
    pub max_zoom: u8,
    #[serde(default, rename = "where")]
    pub filter: Option<String>,
    #[serde(default)]
    pub feature_min_zoom: Option<String>,
    #[serde(default)]
    pub feature_max_zoom: Option<String>,
    // A leading `-` sorts descending.
    #[serde(default)]
    pub sort: Option<String>,
    #[serde(default)]
    pub label_grid: Option<LabelGrid>,
    #[serde(default)]
    pub buffer_px: Option<ZoomValue>,
    pub tolerance_px: ZoomValue,
    pub min_size_px: ZoomValue,
    #[serde(default)]
    pub merge: bool,
    #[serde(default)]
    pub feature_ids: bool,
    #[serde(default, rename = "let", deserialize_with = "ordered")]
    pub lets: Vec<(String, String)>,
    #[serde(default, deserialize_with = "ordered")]
    pub attributes: Vec<(String, String)>,
}

// Point layers: at most `limit` points per cell of `size_px`, in layer order; no grid where either is null.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LabelGrid {
    pub size_px: ZoomValue,
    pub limit: ZoomValue,
}

// A number fixed for the layer, or an expression over `zoom` and the tables.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum ZoomValue {
    Number(f64),
    Expr(String),
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum Scalar {
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
}

fn one_or_many<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<DatasetId>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum OneOrMany {
        One(DatasetId),
        Many(Vec<DatasetId>),
    }
    Ok(match OneOrMany::deserialize(d)? {
        OneOrMany::One(ds) => vec![ds],
        OneOrMany::Many(list) => list,
    })
}

// A table of name = expression pairs in document order.
fn ordered<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<(String, String)>, D::Error> {
    struct Pairs;

    impl<'de> Visitor<'de> for Pairs {
        type Value = Vec<(String, String)>;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a table of name = \"expression\"")
        }

        fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
            let mut pairs = Vec::with_capacity(map.size_hint().unwrap_or(0));
            while let Some(pair) = map.next_entry()? {
                pairs.push(pair);
            }
            Ok(pairs)
        }
    }

    d.deserialize_map(Pairs)
}
