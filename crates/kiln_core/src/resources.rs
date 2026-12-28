use std::path::PathBuf;

use serde::Deserialize;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Resources {
    pub threads: Option<usize>,
    pub memory_mb: Option<u64>,
    pub work_dir: Option<PathBuf>,
    pub cache_dir: Option<PathBuf>,
}

impl Resources {
    pub fn threads(&self) -> usize {
        self.threads
            .unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()))
    }

    pub fn memory_mb(&self) -> u64 {
        self.memory_mb
            .unwrap_or_else(|| crate::rusage::physical_memory_bytes() / (2 << 20))
    }
}
