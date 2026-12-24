use std::collections::BTreeMap;
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};

use kiln_core::{Bbox, DatasetId};
use kiln_settings::{AttributeSpec, KeyColumns, Limits};
use serde::{Deserialize, Serialize};

use crate::{Result, StoreError, io_err, write_synced};

pub const FORMAT: u32 = 7;
pub(crate) const FILE: &str = "manifest.toml";
// In a store from the start of its ingest until its manifest is in place.
pub(crate) const PARTIAL: &str = ".partial";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    pub format: u32,
    #[serde(with = "hex_build")]
    pub engine_build: [u8; 32],
    pub release: String,
    #[serde(with = "extent")]
    pub extent: Extent,
    // The box of every stored vertex, lon/lat; None when the store holds no geometry.
    #[serde(default, skip_serializing_if = "Option::is_none", with = "bounds")]
    pub bounds: Option<Bbox>,
    pub base_level: u8,
    // blake3 of every dataset's id and roots; set by `StoreBuilder::finish`.
    #[serde(with = "hex128")]
    pub root: u128,
    pub limits: Limits,
    #[serde(default, rename = "source")]
    pub sources: Vec<SourceFile>,
    #[serde(rename = "dataset")]
    pub datasets: BTreeMap<DatasetId, DatasetManifest>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Extent {
    Planet,
    Bbox(Bbox),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceFile {
    pub path: String,
    pub bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DatasetManifest {
    pub features: u64,
    pub attributes: Vec<AttributeSpec>,
    // The columns read as the subtype and the class; unset when not recorded.
    #[serde(default, skip_serializing_if = "KeyColumns::is_unset")]
    pub key: KeyColumns,
    // Listed paths missing from the source.
    #[serde(default)]
    pub absent: Vec<String>,
    // blake3 of the shards' base (keep) hashes in shard order.
    #[serde(with = "hex128")]
    pub base_root: u128,
    #[serde(with = "hex128")]
    pub keep_root: u128,
    #[serde(default, rename = "shard")]
    pub shards: Vec<ShardEntry>,
}

// hilbert: first and last z13 cell; cell_box: min x, y, max x, y inclusive; bounds: the same in grid steps.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShardEntry {
    pub name: String,
    pub features: u64,
    pub parts: u64,
    pub pieces: u64,
    pub cells: u64,
    pub vertices: u64,
    pub interiors: u64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub wide: u64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub ranges: u64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub tuples: u64,
    pub bytes: u64,
    pub keep_bytes: u64,
    pub hilbert: [u64; 2],
    pub cell_box: [u32; 4],
    pub bounds: [u32; 4],
    #[serde(with = "hex128")]
    pub base: u128,
    #[serde(with = "hex128")]
    pub keep: u128,
}

impl ShardEntry {
    // Whether any cell of the shard may lie in the z13 Hilbert range `h`.
    #[inline]
    pub fn overlaps(&self, h: &std::ops::Range<u64>) -> bool {
        h.start <= self.hilbert[1] && self.hilbert[0] < h.end
    }
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

fn root(parts: impl IntoIterator<Item = impl AsRef<[u8]>>) -> u128 {
    let mut h = blake3::Hasher::new();
    for p in parts {
        let p = p.as_ref();
        h.update(&(p.len() as u64).to_le_bytes());
        h.update(p);
    }
    u128::from_le_bytes(h.finalize().as_bytes()[..16].try_into().expect("16 bytes"))
}

impl Manifest {
    // The manifest of the store at `dir`, without opening its shards.
    pub fn read(dir: &Path) -> Result<Manifest> {
        read(dir)
    }

    pub(crate) fn seal(&mut self) {
        self.format = FORMAT;
        for d in self.datasets.values_mut() {
            d.features = d.shards.iter().map(|s| s.features).sum();
            d.base_root = root(d.shards.iter().map(|s| s.base.to_le_bytes()));
            d.keep_root = root(d.shards.iter().map(|s| s.keep.to_le_bytes()));
        }
        self.root = root(self.datasets.iter().flat_map(|(id, d)| {
            [
                id.to_string().into_bytes(),
                d.base_root.to_le_bytes().to_vec(),
                d.keep_root.to_le_bytes().to_vec(),
            ]
        }));
    }
}

pub(crate) fn shard_path(dir: &Path, ds: DatasetId, name: &str) -> PathBuf {
    dir.join("base")
        .join(ds.to_string())
        .join(format!("{name}.shard"))
}

pub(crate) fn keep_path(dir: &Path, ds: DatasetId, name: &str) -> PathBuf {
    dir.join("derived")
        .join(ds.to_string())
        .join(format!("{name}.keep"))
}

pub(crate) fn read(dir: &Path) -> Result<Manifest> {
    #[derive(Deserialize)]
    struct Format {
        format: u32,
    }
    let path = dir.join(FILE);
    let text = std::fs::read_to_string(&path).map_err(|e| {
        let unfinished = e.kind() == ErrorKind::NotFound && dir.join(PARTIAL).is_file();
        io_err(&path)(if unfinished {
            Error::new(e.kind(), "the ingest into this store did not finish")
        } else {
            e
        })
    })?;
    let bad = |message: String| StoreError::Manifest {
        path: path.clone(),
        message,
    };
    let format = toml::from_str::<Format>(&text)
        .map_err(|e| bad(e.to_string()))?
        .format;
    if format != FORMAT {
        return Err(bad(format!(
            "store format {format}, but this engine reads format {FORMAT}; re-run `kiln run` with an `[ingest]` section to rebuild it"
        )));
    }
    toml::from_str(&text).map_err(|e| bad(e.to_string()))
}

pub(crate) fn write(dir: &Path, manifest: &Manifest) -> Result<u64> {
    let path = dir.join(FILE);
    let text = toml::to_string(manifest).map_err(|e| StoreError::Manifest {
        path: path.clone(),
        message: e.to_string(),
    })?;
    let part = dir.join(".manifest.tmp");
    write_synced(&part, text.as_bytes())?;
    std::fs::rename(&part, &path).map_err(io_err(&path))?;
    Ok(text.len() as u64)
}

mod hex128 {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(v: &u128, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&format!("{v:032x}"))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<u128, D::Error> {
        let s = String::deserialize(d)?;
        u128::from_str_radix(&s, 16).map_err(|e| D::Error::custom(format!("{s:?}: {e}")))
    }
}

mod hex_build {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    pub fn serialize<S: Serializer>(v: &[u8; 32], s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&v.iter().map(|b| format!("{b:02x}")).collect::<String>())
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<[u8; 32], D::Error> {
        let s = String::deserialize(d)?;
        let bad = || D::Error::custom(format!("engine_build {s:?} is not 64 hex digits"));
        if s.len() != 64 {
            return Err(bad());
        }
        let mut out = [0u8; 32];
        for (i, b) in out.iter_mut().enumerate() {
            *b = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).map_err(|_| bad())?;
        }
        Ok(out)
    }
}

mod bounds {
    use kiln_core::Bbox;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(v: &Option<Bbox>, s: S) -> Result<S::Ok, S::Error> {
        v.map(|b| [b.min_lon, b.min_lat, b.max_lon, b.max_lat])
            .serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<Bbox>, D::Error> {
        Ok(
            Option::<[f64; 4]>::deserialize(d)?.map(|[min_lon, min_lat, max_lon, max_lat]| Bbox {
                min_lon,
                min_lat,
                max_lon,
                max_lat,
            }),
        )
    }
}

mod extent {
    use kiln_core::Bbox;
    use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

    use super::Extent;

    #[derive(Serialize, Deserialize)]
    #[serde(untagged)]
    enum Repr {
        Name(String),
        Bbox([f64; 4]),
    }

    pub fn serialize<S: Serializer>(v: &Extent, s: S) -> Result<S::Ok, S::Error> {
        match v {
            Extent::Planet => Repr::Name("planet".to_owned()),
            Extent::Bbox(b) => Repr::Bbox([b.min_lon, b.min_lat, b.max_lon, b.max_lat]),
        }
        .serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Extent, D::Error> {
        match Repr::deserialize(d)? {
            Repr::Name(name) if name == "planet" => Ok(Extent::Planet),
            Repr::Name(name) => Err(D::Error::custom(format!("unknown extent {name:?}"))),
            Repr::Bbox([min_lon, min_lat, max_lon, max_lat]) => Ok(Extent::Bbox(Bbox {
                min_lon,
                min_lat,
                max_lon,
                max_lat,
            })),
        }
    }
}
