use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::{Counter, Counts, Usage};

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
    labels: Vec<LabelReport>,
    drops: Vec<DropReport>,
    zooms: Vec<ZoomReport>,
    phases: Vec<PhaseReport>,
    datasets: Vec<DatasetReport>,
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
            labels: Vec::new(),
            drops: Vec::new(),
            zooms: Vec::new(),
            phases: Vec::new(),
            datasets: Vec::new(),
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
            usage: crate::rusage::usage(),
            bytes_written: 0,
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

    pub fn add_labels(&self, labels: Vec<LabelReport>) {
        lock(&self.state).labels.extend(labels);
    }

    pub fn add_drops(&self, drops: Vec<DropReport>) {
        lock(&self.state).drops.extend(drops);
    }

    pub fn add_zooms(&self, zooms: Vec<ZoomReport>) {
        lock(&self.state).zooms.extend(zooms);
    }

    pub fn add_phases(&self, phases: Vec<PhaseReport>) {
        lock(&self.state).phases.extend(phases);
    }

    pub fn add_datasets(&self, datasets: Vec<DatasetReport>) {
        lock(&self.state).datasets.extend(datasets);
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
            labels: state.labels.clone(),
            drops: state.drops.clone(),
            zooms: state.zooms.clone(),
            phases: state.phases.clone(),
            datasets: state.datasets.clone(),
            notes: state.notes.clone(),
        };
        drop(state);
        std::fs::write(path, serde_json::to_vec_pretty(&report)?)?;
        Ok(report)
    }
}

// On drop records wall time, CPU time, page faults, peak RSS and bytes written into its Run.
#[must_use = "a stage ends when its guard drops"]
pub struct StageGuard {
    state: Arc<Mutex<State>>,
    name: &'static str,
    start: Instant,
    usage: Usage,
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
        let (a, b) = (self.usage, crate::rusage::usage());
        let mut stage = StageReport::measured(
            self.name,
            wall_s,
            (b.cpu_s() - a.cpu_s()).max(0.0),
            b.peak_rss_bytes,
        );
        stage.user_cpu_s = Some((b.user_s - a.user_s).max(0.0));
        stage.system_cpu_s = Some((b.system_s - a.system_s).max(0.0));
        stage.minor_faults = Some(b.minor_faults.saturating_sub(a.minor_faults));
        stage.major_faults = Some(b.major_faults.saturating_sub(a.major_faults));
        stage.bytes_written = self.bytes_written;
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
    pub labels: Vec<LabelReport>,
    #[serde(default)]
    pub drops: Vec<DropReport>,
    #[serde(default)]
    pub zooms: Vec<ZoomReport>,
    #[serde(default)]
    pub phases: Vec<PhaseReport>,
    #[serde(default)]
    pub datasets: Vec<DatasetReport>,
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
    // Null where the stage is not one stretch of process time (stages measured by their caller).
    #[serde(default)]
    pub user_cpu_s: Option<f64>,
    #[serde(default)]
    pub system_cpu_s: Option<f64>,
    #[serde(default)]
    pub minor_faults: Option<u64>,
    #[serde(default)]
    pub major_faults: Option<u64>,
}

impl StageReport {
    // A stage with only the figures its caller measured.
    pub fn measured(name: &str, wall_s: f64, cpu_s: f64, peak_rss_bytes: u64) -> StageReport {
        StageReport {
            name: name.to_owned(),
            wall_s,
            cpu_s,
            cores: if wall_s > 0.0 { cpu_s / wall_s } else { 0.0 },
            peak_rss_bytes,
            bytes_written: 0,
            user_cpu_s: None,
            system_cpu_s: None,
            minor_faults: None,
            major_faults: None,
        }
    }
}

// Bake only: the counters of one zoom's tasks, every listed counter present.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ZoomReport {
    pub zoom: u8,
    pub counters: BTreeMap<String, u64>,
}

// Bake only: one row per (zoom, layer) that ran a unit, every phase present, in thread nanoseconds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PhaseReport {
    pub zoom: u8,
    pub layer: String,
    pub units_timed: u64,
    pub ns: BTreeMap<String, u64>,
}

// Ingest only: one row per dataset, its stage times and its counters.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DatasetReport {
    pub dataset: String,
    pub stages: BTreeMap<String, f64>,
    pub counters: BTreeMap<String, u64>,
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

// Bake only: one row per (label layer, zoom), summed over its tiles: candidates, those that are paths and
// their points, names and their bytes per language tag, codes, and the layer's unpacked bytes.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LabelReport {
    pub layer: String,
    pub zoom: u8,
    pub candidates: u64,
    pub paths: u64,
    pub path_points: u64,
    pub names: BTreeMap<String, u64>,
    pub name_bytes: BTreeMap<String, u64>,
    pub codes: u64,
    pub bytes: u64,
}

// Bake only: per layer, summed over zooms and units, what each profile stage dropped: class runs
// skipped whole, failed evaluations of `where` and of a feature zoom (a feature is evaluated in
// every unit that reads it, a line per stroke and per range tuple), points over the label grid.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DropReport {
    pub layer: String,
    pub class_runs: u64,
    pub where_evals: u64,
    pub feature_zoom_evals: u64,
    pub label_grid_points: u64,
}
