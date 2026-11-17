#![allow(unused_variables, dead_code)] // skeleton: remove with the last todo!()

use std::cmp::Ordering;

use crate::LayerZoomRule;
use crate::features::OutFeature;

// Layer order: the layer's sort_by ("$class_order" or an output attribute), then tiebreak, then id.
pub(crate) fn layer_order(rule: &LayerZoomRule, a: &OutFeature, b: &OutFeature) -> Ordering {
    todo!()
}
