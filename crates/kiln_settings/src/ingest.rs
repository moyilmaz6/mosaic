use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;

use kiln_core::{DatasetId, GAP_M, GeomKind, SPLIT_ZOOM, Simplify};
use serde::{Deserialize, Serialize};

use crate::SettingsError;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IngestSettings {
    pub store: StoreSettings,
    pub limits: Limits,
    #[serde(default, skip_serializing_if = "Disputes::is_empty")]
    pub disputes: Disputes,
    #[serde(rename = "dataset")]
    pub datasets: BTreeMap<DatasetId, DatasetSettings>,
}

impl IngestSettings {
    pub const DEFAULT_TOML: &'static str = include_str!("../defaults/ingest.toml");

    // The file at `path` replaces the embedded default as a whole.
    pub fn load(path: Option<&Path>) -> Result<IngestSettings, SettingsError> {
        Self::load_with(path, |_| Ok(()))
    }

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

    pub fn canonical(&self) -> String {
        toml::to_string(self).expect("ingest settings serialize to TOML")
    }

    pub fn for_profile(&self, reads: &BTreeMap<DatasetId, BTreeSet<String>>) -> IngestSettings {
        let datasets: BTreeMap<DatasetId, DatasetSettings> = self
            .datasets
            .iter()
            .filter_map(|(id, ds)| {
                let mut from = reads.iter().filter(|(d, _)| d.source() == *id).peekable();
                from.peek()?;
                let read: BTreeSet<&str> = from.flat_map(|(_, r)| r).map(String::as_str).collect();
                let has = |d: Option<DatasetId>| d.is_some_and(|d| reads.contains_key(&d));
                let keep = |specs: &[AttributeSpec]| {
                    let specs = specs.iter().filter(|a| read.contains(a.path.as_str()));
                    specs.cloned().collect()
                };
                let centre = has(id.centre()) || read.contains(SPLIT_ZOOM) || read.contains(GAP_M);
                let label = ds.label && has(id.label());
                let unread = !reads.contains_key(id) && !id.ty.is_overture();
                let ds = DatasetSettings {
                    attributes: keep(&ds.attributes),
                    range_attributes: keep(&ds.range_attributes),
                    ancestors: ds
                        .ancestors
                        .iter()
                        .filter(|a| read.contains(a.as_str()))
                        .cloned()
                        .collect(),
                    natural_earth: ds
                        .natural_earth
                        .iter()
                        .filter(|a| read.contains(a.as_str()))
                        .cloned()
                        .collect(),
                    label,
                    label_only: label && (ds.label_only || unread),
                    centre: ds.centre.clone().filter(|_| centre),
                    ..ds.clone()
                };
                Some((*id, ds))
            })
            .collect();
        let disputes = if datasets.values().any(|ds| !ds.ancestors.is_empty()) {
            self.disputes.clone()
        } else {
            Disputes::default()
        };
        IngestSettings {
            datasets,
            disputes,
            ..self.clone()
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Disputes {
    // ISO 3166-1 alpha-2 codes: among candidate hierarchies or areas, the earliest listed wins.
    pub prefer: Vec<String>,
}

impl Disputes {
    pub fn is_empty(&self) -> bool {
        self.prefer.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoreSettings {
    // Compressed input bytes per store shard; a fixed setting, so store bytes never depend on resources.
    pub shard_bytes: u64,
}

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
    pub attributes: Vec<AttributeSpec>,
    #[serde(default)]
    pub range_attributes: Vec<AttributeSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ancestors: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub natural_earth: Vec<String>,
    #[serde(default, skip_serializing_if = "KeyColumns::is_unset")]
    pub key: KeyColumns,
    #[serde(default, rename = "where", skip_serializing_if = "Option::is_none")]
    pub filter: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub label: bool,
    // With `label`, Natural Earth only: store the label dataset alone, not the polygons.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub label_only: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub centre: Option<CentreSettings>,
    // Line and polygon datasets: how kept vertices are picked; centre lines follow their line dataset.
    #[serde(default, skip_serializing_if = "Simplify::is_dp")]
    pub simplify: Simplify,
    // Polygon datasets only: each feature cut to Overture's land at ingest.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub on_land: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CentreSettings {
    // Per class, the widest gap in metres between two sides that still pair.
    pub classes: BTreeMap<String, f64>,
    // The shortest stretch in metres along which two sides pair.
    pub min_run_m: f64,
}

impl DatasetSettings {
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

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyColumns {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtype: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
}

impl KeyColumns {
    pub fn is_unset(&self) -> bool {
        self.subtype.is_none() && self.class.is_none()
    }

    pub fn roles(&self) -> [Option<&str>; 2] {
        [self.subtype.as_deref(), self.class.as_deref()]
    }
}

impl fmt::Display for KeyColumns {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let set = ["subtype", "class"].into_iter().zip(self.roles());
        let set: Vec<String> = set
            .filter_map(|(role, path)| Some(format!("{role} = {:?}", path?)))
            .collect();
        if set.is_empty() {
            f.write_str("{}")
        } else {
            write!(f, "{{ {} }}", set.join(", "))
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttributeSpec {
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
