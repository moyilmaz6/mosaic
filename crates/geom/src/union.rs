#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use kiln_core::report::Counters;

use crate::{RingGroups, Rings};

// One output feature per group, in group order; a result still invalid is dropped and counted.
pub fn union(groups: &RingGroups, out: &mut Rings, counters: &mut Counters) {
    todo!()
}
