use std::path::PathBuf;

use serde::Deserialize;

// Resource flags; they never change output bytes. None = default.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Resources {
    pub threads: Option<usize>,
    pub memory_mb: Option<u64>,
    pub work_dir: Option<PathBuf>,
    pub cache_dir: Option<PathBuf>,
}

impl Resources {
    // Default: all cores.
    pub fn threads(&self) -> usize {
        self.threads
            .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()))
    }

    // Default: a placeholder share of physical RAM.
    pub fn memory_mb(&self) -> u64 {
        self.memory_mb
            .unwrap_or_else(|| crate::rusage::physical_memory_bytes() / (2 << 20))
    }
}
