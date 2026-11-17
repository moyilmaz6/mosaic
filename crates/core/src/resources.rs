#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use std::path::PathBuf;

// Resource flags; they never change output bytes. None = default.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Resources {
    pub threads: Option<usize>,
    pub memory_mb: Option<u64>,
    pub work_dir: Option<PathBuf>,
}

impl Resources {
    // Default: all cores.
    pub fn threads(&self) -> usize {
        todo!()
    }

    // Default: a placeholder share of physical RAM.
    pub fn memory_mb(&self) -> u64 {
        todo!()
    }
}
