// The archive format, item outputs and the key file are private to this crate.

mod archive;
mod format;
mod item;
mod join;
mod keys;

use std::fs::File;
use std::path::{Path, PathBuf};

use kiln_core::{Bbox, ItemId};

pub use archive::Archive;
pub use item::ItemWriter;
pub use join::join;

// One layer's bytes of one tile; empty units are not passed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnitBytes<'a> {
    // Index into ArchiveMeta.layers.
    pub layer: u16,
    // None for a fill unit, which gets no key row.
    pub key: Option<[u8; 16]>,
    pub bytes: &'a [u8],
}

#[derive(Clone, Debug, PartialEq)]
pub struct ArchiveMeta {
    pub name: String,
    pub attribution: String,
    // Profile layer order; also the key file's layer-name table.
    pub layers: Vec<VectorLayer>,
    pub min_zoom: u8,
    pub max_zoom: u8,
    pub bounds: Bbox,
    // The profile's [metadata] table, passed through as is.
    pub extra: serde_json::Map<String, serde_json::Value>,
    pub engine_build: [u8; 32],
    pub profile_hash: [u8; 32],
    pub store_root: u128,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VectorLayer {
    pub id: String,
    pub min_zoom: u8,
    pub max_zoom: u8,
    // Attribute name -> "String" | "Number" | "Boolean".
    pub fields: Vec<(String, String)>,
}

#[derive(Debug, thiserror::Error)]
pub enum PmtilesError {
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{path}: {message}")]
    Format { path: PathBuf, message: String },
    #[error("item {item:?}: {message}")]
    Item { item: ItemId, message: String },
}

pub type Result<T, E = PmtilesError> = std::result::Result<T, E>;

pub(crate) fn io_err(path: &Path) -> impl FnOnce(std::io::Error) -> PmtilesError + '_ {
    move |source| PmtilesError::Io {
        path: path.to_path_buf(),
        source,
    }
}

#[allow(unsafe_code)]
pub(crate) fn map_file(path: &Path) -> Result<memmap2::Mmap> {
    let file = File::open(path).map_err(io_err(path))?;
    // SAFETY: archives and key files are replaced by rename, never modified in place.
    unsafe { memmap2::Mmap::map(&file) }.map_err(io_err(path))
}
