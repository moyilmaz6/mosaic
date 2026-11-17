#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use kiln_core::report::Run;
use kiln_core::{ClassKey, DatasetId};
use kiln_settings::IngestSettings;

use crate::records::LineRec;
use crate::{IngestCtx, Result, WholeFeature};

// Line records per join cell into strokes (`cell_strokes`), then cut into pieces.
pub(crate) fn run(ctx: &IngestCtx, run: &mut Run) -> Result<()> {
    todo!()
}

// The strokes of one join cell, whole, with ranges, vertex keep-zooms and part keep; also used by
// `whole_features`. `lines`: the cell's records in id order; `classes`: the dataset's class dictionary.
pub(crate) fn cell_strokes(
    ds: DatasetId,
    lines: &[LineRec],
    classes: &[ClassKey],
    settings: &IngestSettings,
    out: &mut Vec<WholeFeature>,
) {
    todo!()
}
