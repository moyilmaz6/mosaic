#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use kiln_core::report::Run;

use crate::{BakeOptions, Result};

// Re-bakes on every profile change, with the archive just written as the cache.
pub(crate) fn watch(opts: &BakeOptions, run: &mut Run) -> Result<()> {
    todo!()
}
