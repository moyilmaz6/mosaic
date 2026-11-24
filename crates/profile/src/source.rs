use std::collections::BTreeMap;
use std::fmt;

use kiln_core::DatasetId;
use serde::de::{MapAccess, Visitor};
use serde::ser::SerializeSeq;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

// A profile as written, from TOML or a `Builder`; expressions are source strings, checked by
// `Profile::compile`.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileSource {
    pub name: String,
    pub attribution: String,
    pub extent: u32,
    pub max_zoom: u8,
    // Passed into the PMTiles metadata JSON as is.
    #[serde(default, skip_serializing_if = "toml::Table::is_empty")]
    pub metadata: toml::Table,
    // Lookup tables by name, each keyed by string.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tables: BTreeMap<String, BTreeMap<String, Scalar>>,
    // Named expressions any layer may read; each layer compiles only the ones it reads.
    #[serde(
        default,
        rename = "let",
        deserialize_with = "ordered",
        serialize_with = "ordered_out",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub lets: Vec<(String, String)>,
    // Array order = layer order in every tile.
    #[serde(rename = "layer")]
    pub layers: Vec<LayerSource>,
}

impl ProfileSource {
    // The canonical TOML: it loads back to an equal `ProfileSource`.
    pub fn to_toml(&self) -> Result<String, toml::ser::Error> {
        toml::to_string(self)
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LayerSource {
    pub name: String,
    #[serde(deserialize_with = "one_or_many", serialize_with = "one_or_many_out")]
    pub from: Vec<DatasetId>,
    pub min_zoom: u8,
    pub max_zoom: u8,
    #[serde(default, rename = "where", skip_serializing_if = "Option::is_none")]
    pub filter: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature_min_zoom: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feature_max_zoom: Option<String>,
    // Ascending, nulls last: `-rank` sorts a number descending.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_grid: Option<LabelGrid>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub buffer_px: Option<ZoomValue>,
    pub tolerance_px: ZoomValue,
    pub min_size_px: ZoomValue,
    #[serde(default, skip_serializing_if = "Merge::is_off")]
    pub merge: Merge,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub feature_ids: bool,
    #[serde(
        default,
        rename = "let",
        deserialize_with = "ordered",
        serialize_with = "ordered_out",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub lets: Vec<(String, String)>,
    #[serde(
        default,
        deserialize_with = "ordered",
        serialize_with = "ordered_out",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub attributes: Vec<(String, String)>,
    #[serde(default, rename = "example", skip_serializing_if = "Vec::is_empty")]
    pub examples: Vec<ExampleSource>,
}

// Point layers: at most `limit` points per cell of `size_px`, in layer order; no grid where either is null.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LabelGrid {
    pub size_px: ZoomValue,
    pub limit: ZoomValue,
}

// `merge = true` in a polygon layer unions the features of equal attributes; `merge = { min_length_px = N }`
// in a line layer joins the lines of equal attributes and sort key that meet end to end, within the tile
// and its buffer, then drops joined lines shorter than N px that are spurs or stand apart from the network.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Merge {
    Union(bool),
    Lines(LineMerge),
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LineMerge {
    pub min_length_px: ZoomValue,
}

impl Merge {
    pub fn is_off(&self) -> bool {
        *self == Merge::Union(false)
    }

    pub fn union(&self) -> bool {
        *self == Merge::Union(true)
    }

    pub fn lines(&self) -> Option<&LineMerge> {
        match self {
            Merge::Lines(m) => Some(m),
            Merge::Union(_) => None,
        }
    }
}

impl Default for Merge {
    fn default() -> Merge {
        Merge::Union(false)
    }
}

// A number fixed for the layer, or an expression over `zoom` and the tables.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum ZoomValue {
    Number(f64),
    Expr(String),
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Scalar {
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
}

// A feature and what the layer must make of it, checked when the profile compiles. `feature` maps
// a path or built-in (`class`, `area_m2`, `names.primary`) to its value: lists as arrays, maps as
// tables. Either `expect` (a subset of the layer's attributes) or `drop = true`.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ExampleSource {
    pub zoom: u8,
    pub feature: toml::Table,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expect: Option<toml::Table>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub drop: bool,
}

impl From<f64> for ZoomValue {
    fn from(x: f64) -> Self {
        ZoomValue::Number(x)
    }
}

impl From<&str> for ZoomValue {
    fn from(s: &str) -> Self {
        ZoomValue::Expr(s.to_owned())
    }
}

impl From<String> for ZoomValue {
    fn from(s: String) -> Self {
        ZoomValue::Expr(s)
    }
}

impl From<bool> for Scalar {
    fn from(b: bool) -> Self {
        Scalar::Bool(b)
    }
}

impl From<i64> for Scalar {
    fn from(i: i64) -> Self {
        Scalar::Int(i)
    }
}

impl From<f64> for Scalar {
    fn from(x: f64) -> Self {
        Scalar::Float(x)
    }
}

impl From<&str> for Scalar {
    fn from(s: &str) -> Self {
        Scalar::Str(s.to_owned())
    }
}

impl From<String> for Scalar {
    fn from(s: String) -> Self {
        Scalar::Str(s)
    }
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

fn one_or_many_out<S: Serializer>(from: &[DatasetId], s: S) -> Result<S::Ok, S::Error> {
    match from {
        [one] => one.serialize(s),
        many => {
            let mut seq = s.serialize_seq(Some(many.len()))?;
            for ds in many {
                seq.serialize_element(ds)?;
            }
            seq.end()
        }
    }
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

fn ordered_out<S: Serializer>(pairs: &[(String, String)], s: S) -> Result<S::Ok, S::Error> {
    s.collect_map(pairs.iter().map(|(k, v)| (k, v)))
}
