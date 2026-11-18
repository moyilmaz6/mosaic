use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::{Counter, Counts};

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
    notes: Vec<String>,
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Run {
    // `build`: the engine build id, computed by the binary's build script.
    pub fn new(command: &str, build: [u8; 32]) -> Run {
        let state = State {
            command: command.to_owned(),
            build,
            stages: Vec::new(),
            counters: BTreeMap::new(),
            disk: BTreeMap::new(),
            layers: Vec::new(),
            notes: Vec::new(),
        };
        Run {
            state: Arc::new(Mutex::new(state)),
        }
    }

    pub fn build(&self) -> [u8; 32] {
        lock(&self.state).build
    }

    pub fn stage(&self, name: &'static str) -> StageGuard {
        StageGuard {
            state: Arc::clone(&self.state),
            name,
            start: Instant::now(),
            cpu_start_s: crate::rusage::usage().0,
            bytes_written: 0,
        }
    }

    pub fn add_counters(&self, counters: &Counters) {
        let mut state = lock(&self.state);
        for (name, n) in counters {
            *state.counters.entry((*name).to_owned()).or_default() += n;
        }
    }

    pub fn add_counts(&self, counts: &Counts) {
        let mut state = lock(&self.state);
        for c in Counter::ALL.into_iter().filter(|&c| counts[c] > 0) {
            *state.counters.entry(c.name().to_owned()).or_default() += counts[c];
        }
    }

    // A stage measured by its caller, for stages that overlap in time.
    pub fn add_stage(&self, stage: StageReport) {
        lock(&self.state).stages.push(stage);
    }

    pub fn add_note(&self, note: String) {
        lock(&self.state).notes.push(note);
    }

    pub fn add_disk(&self, path: &Path, bytes: u64) {
        lock(&self.state)
            .disk
            .insert(path.display().to_string(), bytes);
    }

    pub fn add_layers(&self, layers: Vec<LayerReport>) {
        lock(&self.state).layers.extend(layers);
    }

    // Writes the report as JSON to `path`.
    pub fn finish(self, path: &Path) -> std::io::Result<RunReport> {
        let state = lock(&self.state);
        let report = RunReport {
            command: state.command.clone(),
            build_id: blake3::Hash::from_bytes(state.build).to_hex().to_string(),
            stages: state.stages.clone(),
            counters: state.counters.clone(),
            disk: state.disk.clone(),
            layers: state.layers.clone(),
            notes: state.notes.clone(),
        };
        drop(state);
        std::fs::write(path, serde_json::to_vec_pretty(&report)?)?;
        Ok(report)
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
        self.bytes_written += bytes;
    }
}

impl Drop for StageGuard {
    fn drop(&mut self) {
        let wall_s = self.start.elapsed().as_secs_f64();
        let (cpu_total_s, peak_rss_bytes) = crate::rusage::usage();
        let cpu_s = (cpu_total_s - self.cpu_start_s).max(0.0);
        let stage = StageReport {
            name: self.name.to_owned(),
            wall_s,
            cpu_s,
            cores: if wall_s > 0.0 { cpu_s / wall_s } else { 0.0 },
            peak_rss_bytes,
            bytes_written: self.bytes_written,
        };
        lock(&self.state).stages.push(stage);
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
    #[serde(default)]
    pub notes: Vec<String>,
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

// Bake only: one row per (layer, zoom), over the data units (a fill unit has no key row; `units.fill`
// counts them).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayerReport {
    pub layer: String,
    pub zoom: u8,
    pub units: u64,
    pub bytes_total: u64,
    pub bytes_max: u64,
    pub bytes_p99: u64,
}
