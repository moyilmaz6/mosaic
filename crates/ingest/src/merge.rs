#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use kiln_core::report::Run;

use crate::{IngestCtx, Result};

// Merges every feature, piece and interior run, dedupes by id and writes the base through StoreWriter.
pub(crate) fn run(ctx: &IngestCtx, run: &mut Run) -> Result<()> {
    todo!()
}
