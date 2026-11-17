#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use std::path::PathBuf;

use kiln_core::{Bbox, DatasetId, OvertureType};

use crate::{IngestOptions, Result, Source, WholeFeature};

// Whole features with facts and keep-zooms by the store's rules (own shared sort; whole strokes for lines); for kiln-check.
pub fn whole_features(opts: &IngestOptions, ds: DatasetId) -> Result<WholeFeatures> {
    todo!()
}

pub struct WholeFeatures {}

impl Iterator for WholeFeatures {
    type Item = Result<WholeFeature>;

    fn next(&mut self) -> Option<Result<WholeFeature>> {
        todo!()
    }
}

// One Parquet file of the source; read through parquet's ChunkReader (std File or remote::HttpFile).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SourceFile {
    pub ty: OvertureType,
    pub location: Location,
    pub bytes: u64,
    pub etag: Option<String>,
    // From STAC for a remote source; None when unknown.
    pub bbox: Option<Bbox>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Location {
    Local(PathBuf),
    Remote(String),
}

// Files of one type that may hold features in `bbox`; a remote source asks `remote::list_files`.
pub(crate) fn list_files(
    source: &Source,
    ty: OvertureType,
    bbox: Option<Bbox>,
) -> Result<Vec<SourceFile>> {
    todo!()
}
