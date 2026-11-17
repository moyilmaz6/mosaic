#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use kiln_core::ItemId;
use kiln_core::report::Counters;

use crate::{BakeCtx, Result};

// Pure: writes the item's outputs for every zoom; done = its outputs exist.
pub fn bake_item(ctx: &BakeCtx, item: ItemId) -> Result<Counters> {
    todo!()
}
