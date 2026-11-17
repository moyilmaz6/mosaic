#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde::{Deserialize, Serialize};

// Returned by pure work, merged by the caller with `Run::add_counters`.
pub type Counters = BTreeMap<&'static str, u64>;

// One command's measurements; stages may be opened while `&mut Run` is passed on.
pub struct Run {
    state: Arc<Mutex<State>>,
}

struct State {
    command: String,
    build: [u8; 32],
    stages: Vec<StageReport>,
    counters: BTreeMap<String, u64>,
    disk: BTreeMap<String, u64>,
    layers: Vec<LayerReport>,
}

impl Run {
    // `build`: the engine build id, computed by the binary's build script.
    pub fn new(command: &str, build: [u8; 32]) -> Run {
        todo!()
    }

    pub fn build(&self) -> [u8; 32] {
        todo!()
    }

    pub fn stage(&self, name: &'static str) -> StageGuard {
        todo!()
    }

    pub fn add_counters(&self, counters: &Counters) {
        todo!()
    }

    pub fn add_disk(&self, path: &Path, bytes: u64) {
        todo!()
    }

    pub fn add_layers(&self, layers: Vec<LayerReport>) {
        todo!()
    }

    // Writes the report as JSON to `path`.
    pub fn finish(self, path: &Path) -> std::io::Result<RunReport> {
        todo!()
    }
}

// On drop records wall_s, cpu_s, cores, peak_rss_bytes and bytes_written into its Run.
#[must_use = "a stage ends when its guard drops"]
pub struct StageGuard {
    state: Arc<Mutex<State>>,
    name: &'static str,
    start: Instant,
    cpu_start_s: f64,
    bytes_written: u64,
}

impl StageGuard {
    pub fn add_bytes(&mut self, bytes: u64) {
        todo!()
    }
}

impl Drop for StageGuard {
    fn drop(&mut self) {
        todo!()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RunReport {
    pub command: String,
    pub build_id: String,
    pub stages: Vec<StageReport>,
    pub counters: BTreeMap<String, u64>,
    pub disk: BTreeMap<String, u64>,
    pub layers: Vec<LayerReport>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StageReport {
    pub name: String,
    pub wall_s: f64,
    pub cpu_s: f64,
    pub cores: f64,
    pub peak_rss_bytes: u64,
    pub bytes_written: u64,
}

// Bake only: one row per (layer, zoom).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayerReport {
    pub layer: String,
    pub zoom: u8,
    pub units: u64,
    pub bytes_total: u64,
    pub bytes_max: u64,
    pub bytes_p99: u64,
    pub features_max: u64,
}
