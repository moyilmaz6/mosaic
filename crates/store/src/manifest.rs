use std::collections::BTreeMap;
use std::path::Path;

use kiln_core::{Bbox, ClassCode, ClassKey, DatasetId};
use kiln_settings::{AttributeSpec, Limits};
use serde::{Deserialize, Serialize};

use crate::{Result, StoreError};

// The logical manifest; its TOML form (`manifest.toml`) is private to this crate.
#[derive(Clone, Debug, PartialEq)]
pub struct Manifest {
    pub format: u32,
    pub engine_build: [u8; 32],
    pub release: String,
    pub extent: Extent,
    pub base_level: u8,
    pub low_levels: u8,
    pub merkle_root: u128,
    // Merkle root of the parent store, for cuts.
    pub cut_of: Option<u128>,
    pub limits: Limits,
    pub sources: Vec<SourceFile>,
    pub datasets: BTreeMap<DatasetId, DatasetManifest>,
}

impl Manifest {
    pub fn class_key(&self, ds: DatasetId, class: ClassCode) -> Option<&ClassKey> {
        self.datasets.get(&ds)?.classes.get(usize::from(class.0))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Extent {
    Planet,
    Bbox(Bbox),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceFile {
    pub path: String,
    pub bytes: u64,
    pub etag: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DatasetManifest {
    // The dataset's u8 code.
    pub index: u8,
    pub features: u64,
    // Sorted; a ClassCode indexes this list.
    pub classes: Vec<ClassKey>,
    pub attributes: Vec<AttributeSpec>,
    pub range_attributes: Vec<AttributeSpec>,
    // Listed paths missing from the source.
    pub absent: Vec<String>,
}

// What `StoreWriter::create` needs; the writer fills in format, engine build, counts, codes and root.
#[derive(Clone, Debug, PartialEq)]
pub struct ManifestBase {
    pub release: String,
    pub extent: Extent,
    pub low_levels: u8,
    pub limits: Limits,
    pub cut_of: Option<u128>,
    pub sources: Vec<SourceFile>,
    pub datasets: BTreeMap<DatasetId, DatasetBase>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct DatasetBase {
    pub classes: Vec<ClassKey>,
    pub attributes: Vec<AttributeSpec>,
    pub range_attributes: Vec<AttributeSpec>,
    pub absent: Vec<String>,
}

pub(crate) const FORMAT: u32 = 1;
pub(crate) const FILE: &str = "manifest.toml";

#[derive(Serialize, Deserialize)]
struct Repr {
    format: u32,
    engine_build: String,
    release: String,
    extent: ExtentRepr,
    base_level: u8,
    low_levels: u8,
    merkle_root: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cut_of: Option<String>,
    limits: Limits,
    #[serde(default, rename = "source")]
    sources: Vec<SourceRepr>,
    #[serde(rename = "dataset")]
    datasets: BTreeMap<DatasetId, DatasetRepr>,
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum ExtentRepr {
    Name(String),
    Bbox([f64; 4]),
}

#[derive(Serialize, Deserialize)]
struct SourceRepr {
    path: String,
    bytes: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    etag: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct ClassRepr {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    subtype: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    class: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct DatasetRepr {
    index: u8,
    features: u64,
    classes: Vec<ClassRepr>,
    attributes: Vec<AttributeSpec>,
    #[serde(default)]
    range_attributes: Vec<AttributeSpec>,
    #[serde(default)]
    absent: Vec<String>,
}

fn hex(v: u128) -> String {
    format!("{v:032x}")
}

pub(crate) fn read(dir: &Path) -> Result<Manifest> {
    let path = dir.join(FILE);
    let text = std::fs::read_to_string(&path).map_err(|source| StoreError::Io {
        path: path.clone(),
        source,
    })?;
    let bad = |message: String| StoreError::Manifest {
        path: path.clone(),
        message,
    };
    let repr: Repr = toml::from_str(&text).map_err(|e| bad(e.to_string()))?;
    let hex128 = |s: &str| u128::from_str_radix(s, 16).map_err(|e| bad(format!("{s:?}: {e}")));
    let mut engine_build = [0u8; 32];
    if repr.engine_build.len() != 64 {
        return Err(bad("engine_build is not 64 hex digits".to_owned()));
    }
    for (i, byte) in engine_build.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&repr.engine_build[2 * i..2 * i + 2], 16)
            .map_err(|e| bad(format!("engine_build: {e}")))?;
    }
    let extent = match repr.extent {
        ExtentRepr::Name(name) if name == "planet" => Extent::Planet,
        ExtentRepr::Name(name) => return Err(bad(format!("unknown extent {name:?}"))),
        ExtentRepr::Bbox([min_lon, min_lat, max_lon, max_lat]) => Extent::Bbox(Bbox {
            min_lon,
            min_lat,
            max_lon,
            max_lat,
        }),
    };
    Ok(Manifest {
        format: repr.format,
        engine_build,
        release: repr.release,
        extent,
        base_level: repr.base_level,
        low_levels: repr.low_levels,
        merkle_root: hex128(&repr.merkle_root)?,
        cut_of: repr.cut_of.as_deref().map(hex128).transpose()?,
        limits: repr.limits,
        sources: repr
            .sources
            .into_iter()
            .map(|s| SourceFile {
                path: s.path,
                bytes: s.bytes,
                etag: s.etag,
            })
            .collect(),
        datasets: repr
            .datasets
            .into_iter()
            .map(|(id, d)| {
                let manifest = DatasetManifest {
                    index: d.index,
                    features: d.features,
                    classes: d
                        .classes
                        .into_iter()
                        .map(|c| ClassKey {
                            subtype: c.subtype,
                            class: c.class,
                        })
                        .collect(),
                    attributes: d.attributes,
                    range_attributes: d.range_attributes,
                    absent: d.absent,
                };
                (id, manifest)
            })
            .collect(),
    })
}

pub(crate) fn write(dir: &Path, manifest: &Manifest) -> Result<()> {
    let path = dir.join(FILE);
    let repr = Repr {
        format: manifest.format,
        engine_build: manifest
            .engine_build
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect(),
        release: manifest.release.clone(),
        extent: match manifest.extent {
            Extent::Planet => ExtentRepr::Name("planet".to_owned()),
            Extent::Bbox(b) => ExtentRepr::Bbox([b.min_lon, b.min_lat, b.max_lon, b.max_lat]),
        },
        base_level: manifest.base_level,
        low_levels: manifest.low_levels,
        merkle_root: hex(manifest.merkle_root),
        cut_of: manifest.cut_of.map(hex),
        limits: manifest.limits.clone(),
        sources: manifest
            .sources
            .iter()
            .map(|s| SourceRepr {
                path: s.path.clone(),
                bytes: s.bytes,
                etag: s.etag.clone(),
            })
            .collect(),
        datasets: manifest
            .datasets
            .iter()
            .map(|(id, d)| {
                let repr = DatasetRepr {
                    index: d.index,
                    features: d.features,
                    classes: d
                        .classes
                        .iter()
                        .map(|c| ClassRepr {
                            subtype: c.subtype.clone(),
                            class: c.class.clone(),
                        })
                        .collect(),
                    attributes: d.attributes.clone(),
                    range_attributes: d.range_attributes.clone(),
                    absent: d.absent.clone(),
                };
                (*id, repr)
            })
            .collect(),
    };
    let text = toml::to_string(&repr).map_err(|e| StoreError::Manifest {
        path: path.clone(),
        message: e.to_string(),
    })?;
    std::fs::write(&path, text).map_err(|source| StoreError::Io { path, source })
}
