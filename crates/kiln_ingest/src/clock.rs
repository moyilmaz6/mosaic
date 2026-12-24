use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Instant;

use kiln_core::report::DatasetReport;
use kiln_core::{Counter, Counts, DatasetId, usage};

use crate::{Result, write};

const DATASET_COUNTERS: [Counter; 24] = [
    Counter::FeaturesRead,
    Counter::VerticesRead,
    Counter::LinesRead,
    Counter::LineVerticesIn,
    Counter::LinesCut,
    Counter::LineCuts,
    Counter::LineBorderEnds,
    Counter::StrokesRejoined,
    Counter::ChunkBytes,
    Counter::FeaturesMapped,
    Counter::VerticesMapped,
    Counter::PiecesMapped,
    Counter::SharedVertices,
    Counter::SharedSegments,
    Counter::Strokes,
    Counter::Ranges,
    Counter::LineVerticesStored,
    Counter::ShardsWritten,
    Counter::FeaturesWritten,
    Counter::PartsWritten,
    Counter::PiecesWritten,
    Counter::CellsWritten,
    Counter::VerticesWritten,
    Counter::InteriorsWritten,
];

pub(crate) fn dataset_reports(
    per: &BTreeMap<DatasetId, Counts>,
    times: &StageTimes,
) -> Vec<DatasetReport> {
    per.iter()
        .map(|(&ds, counts)| {
            let mut stages = BTreeMap::new();
            for stage in Stage::ALL {
                let t = times.get(&(ds, stage)).copied().unwrap_or_default();
                let name = stage.name();
                stages.insert(format!("{name}.{}", stage.clock()), t.seconds);
                if stage == Stage::Write {
                    stages.insert(format!("{name}.bytes"), t.bytes as f64);
                }
            }
            DatasetReport {
                dataset: ds.to_string(),
                stages,
                counters: DATASET_COUNTERS
                    .iter()
                    .map(|&c| (c.name().to_owned(), counts[c]))
                    .collect(),
            }
        })
        .collect()
}

// map, shared and strokes in thread CPU seconds; write in wall seconds of each shard's write.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Stage {
    Map,
    Shared,
    Strokes,
    Write,
}

impl Stage {
    const ALL: [Stage; 4] = [Stage::Map, Stage::Shared, Stage::Strokes, Stage::Write];

    fn name(self) -> &'static str {
        match self {
            Stage::Map => "map",
            Stage::Shared => "shared",
            Stage::Strokes => "strokes",
            Stage::Write => "write",
        }
    }

    fn clock(self) -> &'static str {
        match self {
            Stage::Write => "wall_s",
            _ => "cpu_s",
        }
    }
}

pub(crate) type StageTimes = BTreeMap<(DatasetId, Stage), StageTotals>;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct StageTotals {
    seconds: f64,
    bytes: u64,
}

// Map and write overlap: map CPU is summed per row group on its thread; write is the rest of the pass.
pub(crate) struct Clock {
    pub(crate) start: Instant,
    pub(crate) map_cpu_ns: AtomicU64,
    left: AtomicUsize,
    pub(crate) map_end: OnceLock<(f64, u64)>,
    pub(crate) write_start: OnceLock<Instant>,
    // Taken once per row group, work block or shard, never per row.
    per: Mutex<StageTimes>,
}

impl Clock {
    pub(crate) fn new(row_groups: usize) -> Clock {
        Clock {
            start: Instant::now(),
            map_cpu_ns: AtomicU64::new(0),
            left: AtomicUsize::new(row_groups),
            map_end: OnceLock::new(),
            write_start: OnceLock::new(),
            per: Mutex::new(BTreeMap::new()),
        }
    }

    pub(crate) fn into_times(self) -> StageTimes {
        self.per
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner)
    }

    fn add(&self, ds: DatasetId, stage: Stage, seconds: f64, bytes: u64) {
        let mut per = self.per.lock().unwrap_or_else(PoisonError::into_inner);
        let t = per.entry((ds, stage)).or_default();
        t.seconds += seconds;
        t.bytes += bytes;
    }

    // CPU of the map pass, which shared and strokes work counts toward.
    pub fn cpu(&self, ds: DatasetId, stage: Stage, cpu_s: f64) {
        self.map_cpu_ns
            .fetch_add((cpu_s * 1e9) as u64, Ordering::Relaxed);
        self.add(ds, stage, cpu_s, 0);
    }

    pub(crate) fn seconds(&self, ds: DatasetId, stage: Stage) -> f64 {
        let per = self.per.lock().unwrap_or_else(PoisonError::into_inner);
        per.get(&(ds, stage)).map_or(0.0, |t| t.seconds)
    }

    pub fn mapped(&self, ds: DatasetId, cpu_s: f64) {
        self.cpu(ds, Stage::Map, cpu_s);
        if self.left.fetch_sub(1, Ordering::AcqRel) == 1 {
            let _ = self
                .map_end
                .set((self.start.elapsed().as_secs_f64(), usage().peak_rss_bytes));
        }
    }

    // Times one shard's write and records the bytes it wrote.
    pub fn write(
        &self,
        ds: DatasetId,
        f: impl FnOnce() -> Result<write::Written>,
    ) -> Result<write::Written> {
        let t = Instant::now();
        let w = f()?;
        let bytes = w.entry.as_ref().map_or(0, |e| e.bytes + e.keep_bytes);
        self.add(ds, Stage::Write, t.elapsed().as_secs_f64(), bytes);
        Ok(w)
    }
}
