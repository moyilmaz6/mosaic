#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use std::path::Path;

use kiln_core::ItemId;
use kiln_core::report::Run;

use crate::{ArchiveMeta, Result};

// Writes the archive at `out` and `<out>.keys` from the outputs of exactly `items` under `work`;
// other files there are ignored. Every item must be done.
pub fn join(
    work: &Path,
    items: &[ItemId],
    meta: &ArchiveMeta,
    out: &Path,
    run: &mut Run,
) -> Result<()> {
    todo!()
}
