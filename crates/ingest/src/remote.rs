#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use kiln_core::{Bbox, OvertureType};

use crate::Result;
use crate::source::SourceFile;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub id: String,
    pub base_url: String,
}

// From the Overture STAC catalog.
pub fn latest_release() -> Result<Release> {
    todo!()
}

// Files of one type from the release's STAC collection, filtered by their bboxes.
pub(crate) fn list_files(
    base_url: &str,
    ty: OvertureType,
    bbox: Option<Bbox>,
) -> Result<Vec<SourceFile>> {
    todo!()
}

// A remote Parquet file read by HTTP range requests; implements parquet's ChunkReader.
pub(crate) struct HttpFile {
    url: String,
    len: u64,
}

impl HttpFile {
    pub fn open(url: &str) -> Result<HttpFile> {
        todo!()
    }
}
