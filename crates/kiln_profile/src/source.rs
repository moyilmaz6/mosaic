use std::collections::BTreeMap;
use std::fmt;
use std::marker::PhantomData;

use kiln_core::{DataSource, DatasetId};
use serde::de::value::MapAccessDeserializer;
use serde::de::{Error, MapAccess, Visitor};
use serde::ser::SerializeSeq;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use tessera::Credit;

// A profile as written, from TOML or a `Builder`; expressions are source strings, checked by `Profile::compile`.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ProfileSource {
    pub name: String,
    // Each source the profile reads needs one; a bake writes those of the sources it used.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub credits: BTreeMap<DataSource, Credit>,
    pub max_zoom: u8,
    // Overture's tags (`en`, `zh-Hans`, `pt-BR`); each adds `name:<tag>` to every label layer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub languages: Vec<String>,
    // Passed into the archive's metadata JSON as is, beside the Tessera manifest.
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transliteration: Option<TransliterationSource>,
    // Shaded relief from the elevation source: one more layer, after every `[[layer]]`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relief: Option<ReliefSource>,
    // The layer the `[[model]]` entries go in, after every `[[layer]]` and before relief.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub models: Option<ModelsSource>,
    // Array order = layer order in every tile.
    #[serde(rename = "layer")]
    pub layers: Vec<LayerSource>,
    // Models placed by coordinate; each replaces the building covering its spot, with its parts.
    #[serde(default, rename = "model", skip_serializing_if = "Vec::is_empty")]
    pub placed: Vec<PlacedSource>,
}

impl ProfileSource {
    // The canonical TOML: it loads back to an equal `ProfileSource`.
    pub fn to_toml(&self) -> Result<String, toml::ser::Error> {
        toml::to_string(self)
    }
}

// `cells` is the posts per tile edge less one: a power of two from 1 to 256.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReliefSource {
    pub name: String,
    pub min_zoom: u8,
    pub max_zoom: u8,
    pub cells: u16,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ModelsSource {
    pub name: String,
    pub min_zoom: u8,
    pub max_zoom: u8,
}

// `at` is `[lon, lat]`; `turn` is degrees clockwise from north; `size` is 1.0 as made; `min_zoom` is `[models]`'s unless given.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PlacedSource {
    pub model: String,
    pub at: [f64; 2],
    #[serde(default)]
    pub turn: f64,
    #[serde(default = "size_one")]
    pub size: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_zoom: Option<u8>,
}

fn size_one() -> f64 {
    1.0
}

// `include` is a file of this shape, relative to the profile.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TransliterationSource {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub include: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub countries: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tables: BTreeMap<String, TransliterationTable>,
}

// `map` matches anywhere, `initial` at a word start, `final` where a word ends.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TransliterationTable {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub map: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub initial: BTreeMap<String, String>,
    #[serde(default, rename = "final", skip_serializing_if = "BTreeMap::is_empty")]
    pub word_final: BTreeMap<String, String>,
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
    // A label layer: candidates from point datasets, or from line datasets as paths.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub labels: bool,
    // Label layers: an Int that fits u32, smaller first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rank: Option<String>,
    // Label layers: the local name; a row without one is no candidate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_name: Option<String>,
    // Label layers: the local name's language, a tag of `languages`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub language: Option<String>,
    // Label layers: a short code, Str or Int.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    // Label layers from lines: anchors this many px apart at each zoom.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spacing_px: Option<u32>,
    // Label layers from lines: false gives a point candidate at each anchor.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label_grid: Option<LabelGrid>,
    // The expression naming each feature's class, and the classes in manifest order.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub classes: Vec<String>,
    // Line layers: which line is on top, an Int expression; absent is 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<String>,
    // Lines from `division_boundary.line`, labels from `division.point`: classes and tables per country's view.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub views: bool,
    // A volume layer from polygon datasets: each footprint raised from `base` to `top`, Floats in metres.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub volumes: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub base: Option<String>,
    // Model `class` names at points, turned `turn` degrees clockwise from north, scaled by `size`, both Floats.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub models: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub buffer_px: Option<ZoomValue>,
    pub tolerance_px: ZoomValue,
    pub min_size_px: ZoomValue,
    #[serde(default, skip_serializing_if = "Merge::is_off")]
    pub merge: Merge,
    // Polygon layers: the corner radius in px, by zoom; absent or 0 leaves corners as they are.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smooth: Option<ZoomValue>,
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
        serialize_with = "attributes_out",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub attributes: Vec<(String, Attribute)>,
    #[serde(default, rename = "example", skip_serializing_if = "Vec::is_empty")]
    pub examples: Vec<ExampleSource>,
}

// An output column: `name = "expr"`, or `name = { expr = "...", type = "f32" }` to fix its type.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Attribute {
    pub expr: String,
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub ty: Option<ColumnType>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ColumnType {
    F32,
}

impl<'de> Deserialize<'de> for Attribute {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Attribute, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Typed {
            expr: String,
            #[serde(rename = "type")]
            ty: Option<ColumnType>,
        }

        struct Form;

        impl<'de> Visitor<'de> for Form {
            type Value = Attribute;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an expression, or a table of expr and type")
            }

            fn visit_str<E: Error>(self, expr: &str) -> Result<Attribute, E> {
                Ok(Attribute {
                    expr: expr.to_owned(),
                    ty: None,
                })
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Attribute, A::Error> {
                let Typed { expr, ty } = Typed::deserialize(MapAccessDeserializer::new(map))?;
                Ok(Attribute { expr, ty })
            }
        }

        d.deserialize_any(Form)
    }
}

// Label layers: at most `limit` candidates per cell of `size_px`, in rank order; no grid where either is null.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LabelGrid {
    pub size_px: ZoomValue,
    pub limit: ZoomValue,
}

// `merge`: true unions equal-attribute polygons.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(untagged)]
pub enum Merge {
    Union(bool),
}

impl Merge {
    pub fn is_off(&self) -> bool {
        *self == Merge::Union(false)
    }

    pub fn union(&self) -> bool {
        *self == Merge::Union(true)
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

// `feature` maps a path or built-in to its value; either `expect` (a subset of attributes) or `drop = true`.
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

fn ordered<'de, D: Deserializer<'de>, V: Deserialize<'de>>(
    d: D,
) -> Result<Vec<(String, V)>, D::Error> {
    struct Pairs<V>(PhantomData<V>);

    impl<'de, V: Deserialize<'de>> Visitor<'de> for Pairs<V> {
        type Value = Vec<(String, V)>;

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

    d.deserialize_map(Pairs(PhantomData))
}

fn ordered_out<S: Serializer>(pairs: &[(String, String)], s: S) -> Result<S::Ok, S::Error> {
    s.collect_map(pairs.iter().map(|(k, v)| (k, v)))
}

fn attributes_out<S: Serializer>(
    attributes: &[(String, Attribute)],
    s: S,
) -> Result<S::Ok, S::Error> {
    if attributes.iter().all(|(_, a)| a.ty.is_none()) {
        s.collect_map(attributes.iter().map(|(k, a)| (k, &a.expr)))
    } else {
        s.collect_map(attributes.iter().map(|(k, a)| (k, a)))
    }
}
