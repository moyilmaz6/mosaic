#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use std::collections::BTreeMap;

use kiln_core::report::Run;
use kiln_core::{ClassCode, ClassKey, DatasetId};

use crate::{IngestCtx, Result};

// Files, row groups and columns to read, and the class dictionary of every dataset, fixed before map.
pub(crate) struct IngestPlan {
    classes: BTreeMap<DatasetId, Vec<ClassKey>>,
}

impl IngestPlan {
    // Reads the plan written by `run`.
    pub fn load(ctx: &IngestCtx) -> Result<IngestPlan> {
        todo!()
    }

    // Sorted; a ClassCode indexes this list, as in the manifest.
    pub fn classes(&self, ds: DatasetId) -> &[ClassKey] {
        self.classes.get(&ds).map_or(&[], Vec::as_slice)
    }

    pub fn class_code(&self, ds: DatasetId, key: &ClassKey) -> Option<ClassCode> {
        let i = self.classes(ds).binary_search(key).ok()?;
        u16::try_from(i).ok().map(ClassCode)
    }
}

// Files, row groups, columns, work sizes and class dictionaries. A bbox ingest treats the extract as its world.
pub(crate) fn run(ctx: &IngestCtx, run: &mut Run) -> Result<()> {
    todo!()
}
