#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use kiln_core::report::Counters;

use crate::features::UnitFeatures;

// Groups polygon features whose output attributes are all equal (nulls included) and unions each group;
// a group of one valid polygon passes through. The merged feature takes id, tiebreak and class_order
// from its member that sorts first in layer order.
pub(crate) fn merge(input: &UnitFeatures, out: &mut UnitFeatures, counters: &mut Counters) {
    todo!()
}

// Each feature alone: a valid polygon passes through, an invalid one is a union of one.
pub(crate) fn repair(input: &UnitFeatures, out: &mut UnitFeatures, counters: &mut Counters) {
    todo!()
}
