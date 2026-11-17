// The on-disk form is private to this crate: other crates use only `Store` and `StoreWriter`.

mod attrs;
mod columns;
mod cut;
mod hash;
mod manifest;
mod reader;
mod rows;
mod writer;

use std::path::PathBuf;

pub use cut::{CutOptions, cut};
pub use manifest::{DatasetBase, DatasetManifest, Extent, Manifest, ManifestBase, SourceFile};
pub use reader::{
    Batch, CellEntry, CellInfo, CellRange, FeatureView, Interior, Piece, Store, TupleView,
};
pub use rows::{AttrValue, PartRole, PartRow, RangeRow, StrList, StrMap, Value};
pub use writer::{CellKey, FeatureIn, InteriorIn, PieceIn, StoreWriter, TupleIn};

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
