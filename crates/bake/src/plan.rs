#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use kiln_core::ItemId;
use kiln_store::Store;

use crate::{BakeOptions, RuleSet};

// Work items in Hilbert order; every tile of the bake belongs to exactly one.
pub fn plan(store: &Store, rules: &RuleSet, opts: &BakeOptions) -> Vec<ItemId> {
    todo!()
}
