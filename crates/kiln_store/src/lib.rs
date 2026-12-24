// A store is a manifest and, per dataset, self-contained shard files read by cast; the format is private to this crate.

mod build;
mod format;
mod manifest;
mod view;

use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

pub use build::{
    AttrMut, AttrSize, Head, KeepBuf, ShardBuf, ShardMut, ShardSizes, SparseMut, StoreBuilder,
};
pub use format::{
    BLOCK, CellRow, ClassEntry, ClassRun, FeatureRow, InteriorRow, PartRole, PartRow, PieceRow,
    RANK_ROWS, RangeRow, WideRow,
};
pub use manifest::{DatasetManifest, Extent, FORMAT, Manifest, ShardEntry, SourceFile};
pub use view::{
    Attr, CellView, Column, DatasetView, Lists, ShardView, Sparse, Store, StrList, Strs, Value,
};

// Section tags the writer's byte accounting groups by.
pub mod section {
    pub use crate::format::tag::*;
}

#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{path}: bad manifest: {message}")]
    Manifest { path: PathBuf, message: String },
    #[error("{path}: {message}")]
    Format { path: PathBuf, message: String },
}

pub type Result<T, E = StoreError> = std::result::Result<T, E>;

pub(crate) fn io_err(path: &Path) -> impl FnOnce(std::io::Error) -> StoreError + '_ {
    move |source| StoreError::Io {
        path: path.to_owned(),
        source,
    }
}

pub(crate) fn write_synced(path: &Path, bytes: &[u8]) -> Result<()> {
    File::create(path)
        .and_then(|mut f| f.write_all(bytes).and_then(|()| f.sync_all()))
        .map_err(io_err(path))
}
