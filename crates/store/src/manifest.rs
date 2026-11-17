#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use std::collections::BTreeMap;
use std::path::Path;

use kiln_core::{Bbox, ClassCode, ClassKey, DatasetId};
use kiln_settings::{AttributeSpec, Limits};

use crate::Result;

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

pub(crate) fn read(dir: &Path) -> Result<Manifest> {
    todo!()
}

pub(crate) fn write(dir: &Path, manifest: &Manifest) -> Result<()> {
    todo!()
}
