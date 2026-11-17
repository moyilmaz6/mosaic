#![allow(unused_variables, dead_code)] // skeleton: remove with the last todo!()

use kiln_core::DatasetId;
use kiln_store::FeatureView;

use crate::LayerZoomRule;

impl LayerZoomRule {
    // Whether the unit takes this feature of `ds` (classes, class rules, functions); part keeps aside.
    pub fn selects(&self, ds: DatasetId, feature: &FeatureView<'_>) -> bool {
        todo!()
    }
}
