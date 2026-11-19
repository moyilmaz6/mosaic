// The only crate that reads Parquet.

mod attrs;
mod check;
mod chunk;
mod map;
mod plan;
mod remote;
mod shared;
mod source;
mod strokes;
mod tuple;
mod wkb;
mod write;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::Instant;

use kiln_core::report::{DatasetReport, Run, StageReport};
use kiln_core::{
    BASE_LEVEL, Bbox, Counter, Counts, DatasetId, GeomKind, OvertureType, Resources, WorldXY,
    thread_cpu_s, unproject, usage,
};
use kiln_settings::{IngestSettings, SettingsError};
use kiln_store::{DatasetManifest, Extent, Manifest, SourceFile, Store, StoreBuilder, StoreError};

use crate::shared::Shard;
use rayon::prelude::*;

pub use remote::{Release, latest_release};

#[derive(Clone, Debug, PartialEq)]
pub struct IngestOptions {
    pub source: Source,
    pub store: PathBuf,
    // None = the whole source.
    pub bbox: Option<Bbox>,
    // None = the embedded default settings.
    pub settings: Option<PathBuf>,
    // Read the store back and compare its checksum with the chunks'.
    pub verify: bool,
    pub resources: Resources,
}

// A local hive directory (theme=*/type=*/*.parquet) or a release base URL.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Dir(PathBuf),
    Url(String),
}

impl FromStr for Source {
    type Err = std::convert::Infallible;

    fn from_str(s: &str) -> Result<Source, Self::Err> {
        Ok(if s.starts_with("http://") || s.starts_with("https://") {
            Source::Url(s.trim_end_matches('/').to_owned())
        } else {
            Source::Dir(PathBuf::from(s))
        })
    }
}

#[derive(Debug, thiserror::Error)]
pub enum IngestError {
    #[error(transparent)]
    Settings(#[from] SettingsError),
    #[error(transparent)]
    Parquet(#[from] parquet::errors::ParquetError),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("verify: {0}")]
    Verify(String),
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{url}: {message}")]
    Http { url: String, message: String },
    #[error("{0}")]
    Source(String),
    #[error(transparent)]
    ThreadPool(#[from] rayon::ThreadPoolBuildError),
}

pub type Result<T, E = IngestError> = std::result::Result<T, E>;

// Plan, then map and write shard by shard; the manifest last.
pub fn run(opts: &IngestOptions, run: &mut Run) -> Result<()> {
    let ctx = IngestCtx {
        settings: IngestSettings::load(opts.settings.as_deref())?,
        opts: opts.clone(),
    };
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(opts.resources.threads())
        .build()?;
    pool.install(|| {
        let plan = {
            let _stage = run.stage("ingest.plan");
            plan::build(&ctx, run)?
        };
        let datasets: Vec<DatasetId> = plan.absent.keys().copied().collect();
        let builder = StoreBuilder::create(&opts.store, &datasets)?;
        let (shards, times) = write_store(&ctx, &plan, &builder, run)?;
        let mut checks = BTreeMap::<DatasetId, u128>::new();
        let mut entries = BTreeMap::<DatasetId, Vec<_>>::new();
        let mut per = BTreeMap::<DatasetId, Counts>::new();
        let mut total = Counts::default();
        for (ds, (counts, entry, check)) in shards {
            total += &counts;
            *per.entry(ds).or_default() += &counts;
            let c = checks.entry(ds).or_default();
            *c = c.wrapping_add(check);
            entries.entry(ds).or_default().extend(entry);
        }
        run.add_counts(&total);
        run.add_datasets(dataset_reports(&per, &times));
        let bounds = stored_bounds(entries.values().flatten().map(|e| e.bounds));
        let mut manifest = Manifest {
            format: 0,
            engine_build: run.build(),
            release: plan.release.clone(),
            extent: opts.bbox.map_or(Extent::Planet, Extent::Bbox),
            bounds,
            base_level: BASE_LEVEL,
            root: 0,
            limits: ctx.settings.limits.clone(),
            sources: plan
                .files
                .iter()
                .map(|f| SourceFile {
                    path: f.open.file.location.name(),
                    bytes: f.open.file.bytes,
                })
                .collect(),
            datasets: plan
                .absent
                .iter()
                .map(|(&id, absent)| {
                    let s = &ctx.settings.datasets[&id];
                    // A line dataset's attributes are its tuple fields.
                    let ranged = s
                        .range_attributes
                        .iter()
                        .filter(|_| id.kind == GeomKind::Line);
                    let d = DatasetManifest {
                        index: ctx.settings.dataset_code(id).expect("an enabled dataset"),
                        features: 0,
                        attributes: s.attributes.iter().chain(ranged).cloned().collect(),
                        absent: absent.clone(),
                        base_root: 0,
                        keep_root: 0,
                        shards: entries.remove(&id).unwrap_or_default(),
                    };
                    (id, d)
                })
                .collect(),
        };
        let manifest_bytes = builder.finish(&mut manifest)?;
        let store_bytes: u64 = manifest
            .datasets
            .values()
            .flat_map(|d| &d.shards)
            .map(|s| s.bytes + s.keep_bytes)
            .sum::<u64>()
            + manifest_bytes;
        run.add_disk(&opts.store, store_bytes);
        if opts.verify {
            let _stage = run.stage("ingest.verify");
            let store = Store::open(&opts.store)?;
            for &ds in manifest.datasets.keys() {
                let (want, have) = (
                    checks.get(&ds).copied().unwrap_or(0),
                    check::store(&store, ds),
                );
                let line = format!("{ds}: chunks {want:032x}, store {have:032x}");
                if want != have {
                    return Err(IngestError::Verify(format!("{line}: they differ")));
                }
                run.add_note(format!("verify {line}: equal"));
            }
        }
        Ok(())
    })
}

// The lon/lat box of the shards' bounds (grid steps, inclusive); None when no shard holds a piece.
fn stored_bounds(bounds: impl Iterator<Item = [u32; 4]>) -> Option<Bbox> {
    let b = bounds.fold([u32::MAX, u32::MAX, 0, 0], |a, b| {
        [
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[2].max(b[2]),
            a[3].max(b[3]),
        ]
    });
    if b[0] > b[2] || b[1] > b[3] {
        return None;
    }
    let (min_lon, max_lat) = unproject(WorldXY::from([b[0], b[1]]));
    let (max_lon, min_lat) = unproject(WorldXY::from([b[2], b[3]]));
    Some(Bbox {
        min_lon,
        min_lat,
        max_lon,
        max_lat,
    })
}

// Rows, vertices and bytes of each stage per dataset, as counters.
const DATASET_COUNTERS: [Counter; 20] = [
    Counter::FeaturesRead,
    Counter::VerticesRead,
    Counter::LinesRead,
    Counter::LineVerticesIn,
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

fn dataset_reports(per: &BTreeMap<DatasetId, Counts>, times: &StageTimes) -> Vec<DatasetReport> {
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

// Maps and writes every shard, as many at once as the memory budget allows; returns per shard its dataset, counts, entry and check,
// and the stage times per dataset.
fn write_store(
    ctx: &IngestCtx,
    plan: &plan::IngestPlan,
    builder: &StoreBuilder,
    run: &Run,
) -> Result<(Vec<(DatasetId, Shard)>, StageTimes)> {
    let clock = Clock {
        start: Instant::now(),
        map_cpu_ns: AtomicU64::new(0),
        left: AtomicUsize::new(plan.files.iter().map(|f| f.row_groups.len()).sum()),
        map_end: OnceLock::new(),
        write_start: OnceLock::new(),
        per: Mutex::new(BTreeMap::new()),
    };
    let cpu_start = usage().cpu_s();
    let limits = &ctx.settings.limits;
    let shared_main = |file: &plan::PlannedFile| {
        file.dataset.as_ref().is_some_and(|d| {
            d.id.kind == GeomKind::Polygon && limits.shared_stretches.contains(&d.id)
        })
    };
    // The files of a type with a shared polygon or a line dataset are mapped together and held whole.
    let held_file = |file: &plan::PlannedFile| file.line.is_some() || shared_main(file);
    let mut groups = BTreeMap::<OvertureType, Vec<usize>>::new();
    for (f, file) in plan.files.iter().enumerate().filter(|(_, f)| held_file(f)) {
        groups.entry(file.open.file.ty).or_default().push(f);
    }
    let plain: Vec<&plan::PlannedShard> = plan
        .shards
        .iter()
        .filter(|s| !held_file(&plan.files[s.file]))
        .collect();
    let held: Vec<u64> = groups
        .values()
        .map(|files| {
            let first = &plan.files[files[0]];
            let per_vertex = if shared_main(first) {
                shared::BYTES_PER_VERTEX
            } else {
                0
            }
            .max(if first.line.is_some() {
                strokes::BYTES_PER_VERTEX
            } else {
                0
            });
            files
                .iter()
                .flat_map(|&f| {
                    let file = &plan.files[f];
                    file.row_groups
                        .iter()
                        .map(move |&rg| map::vertices_in(file, rg))
                })
                .sum::<u64>()
                * per_vertex
        })
        .collect();
    let memory = ctx.opts.resources.memory_mb() << 20;
    let largest = held.iter().copied().max().unwrap_or(0);
    // Shared datasets in flight at once: as many of the largest as fit in half the budget, at least one.
    let shared_lanes = (memory / 2)
        .checked_div(largest)
        .unwrap_or(u64::MAX)
        .clamp(1, held.len().max(1) as u64) as usize;
    // A shard in flight holds its chunks, its file buffer and its keys: about 4 x its compressed bytes.
    let per_shard = 4 * ctx.settings.store.shard_bytes;
    let lanes = memory
        .saturating_sub(shared_lanes as u64 * largest)
        .checked_div(per_shard)
        .unwrap_or(1)
        .clamp(1, ctx.opts.resources.threads() as u64)
        .min(plain.len().max(1) as u64) as usize;
    let shared: Vec<Vec<usize>> = groups.into_values().collect();
    let next_shared = AtomicUsize::new(0);
    let next = AtomicUsize::new(0);
    let (lanes, shared) = rayon::join(
        || {
            (0..lanes)
                .into_par_iter()
                .map(|_| {
                    let mut out = Vec::new();
                    while let Some(shard) = plain.get(next.fetch_add(1, Ordering::Relaxed)) {
                        let file = &plan.files[shard.file];
                        let rgs = &file.row_groups[shard.row_groups.clone()];
                        let chunks = map::map_row_groups(ctx, file, rgs, &clock)?;
                        clock.write_start.get_or_init(Instant::now);
                        let ds = file.main();
                        let w = write_plain(ctx, builder, &clock, ds, &shard.name, &chunks)?;
                        out.push((ds.id, shard.name.clone(), w));
                    }
                    Ok(out)
                })
                .collect::<Result<Vec<_>>>()
        },
        || {
            (0..shared_lanes)
                .into_par_iter()
                .map(|_| {
                    let mut out = Vec::new();
                    while let Some(files) = shared.get(next_shared.fetch_add(1, Ordering::Relaxed))
                    {
                        out.extend(run_held(ctx, plan, files, builder, &clock, run)?);
                    }
                    Ok(out)
                })
                .collect::<Result<Vec<_>>>()
        },
    );
    let mut done: Vec<_> = lanes?.into_iter().chain(shared?).flatten().collect();
    done.sort_unstable_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));
    let wall = clock.start.elapsed().as_secs_f64();
    let now = usage();
    let (cpu, peak) = (now.cpu_s(), now.peak_rss_bytes);
    let map_cpu = clock.map_cpu_ns.load(Ordering::Relaxed) as f64 * 1e-9;
    let (map_wall, map_peak) = clock.map_end.get().copied().unwrap_or((0.0, 0));
    let write_wall = clock
        .write_start
        .get()
        .map_or(0.0, |t| wall - t.duration_since(clock.start).as_secs_f64());
    let write_cpu = (cpu - cpu_start - map_cpu).max(0.0);
    run.add_stage(StageReport::measured(
        "ingest.map",
        map_wall,
        map_cpu,
        map_peak,
    ));
    run.add_stage(StageReport::measured(
        "ingest.write",
        write_wall,
        write_cpu,
        peak,
    ));
    let times = clock
        .per
        .into_inner()
        .unwrap_or_else(PoisonError::into_inner);
    Ok((done.into_iter().map(|(ds, _, r)| (ds, r)).collect(), times))
}

fn write_plain(
    ctx: &IngestCtx,
    builder: &StoreBuilder,
    clock: &Clock,
    ds: &plan::MappedDataset,
    name: &str,
    chunks: &[chunk::Chunk],
) -> Result<Shard> {
    let kinds: Vec<_> = ds.attrs.iter().map(|a| a.kind).collect();
    let w = clock.write(ds.id, || {
        write::write_shard(builder, ds.id, &kinds, &[], name, chunks, ctx.opts.verify)
    })?;
    let mut counts = w.counts;
    chunks.iter().for_each(|c| counts += &c.counts);
    Ok((counts, w.entry, w.check))
}

// The files of one type, each row group read once: its main dataset's shards (shared or plain) and its line dataset.
fn run_held(
    ctx: &IngestCtx,
    plan: &plan::IngestPlan,
    files: &[usize],
    builder: &StoreBuilder,
    clock: &Clock,
    run: &Run,
) -> Result<Vec<(DatasetId, String, Shard)>> {
    let first = &plan.files[files[0]];
    let (main, line) = (first.dataset.as_ref(), first.line.as_ref());
    // One pass maps both datasets of a type: its time goes to the main dataset when there is one.
    let mapped_ds = main.or(line.map(|l| &l.ds)).map(|d| d.id);
    let shared = main.is_some_and(|d| {
        d.id.kind == GeomKind::Polygon && ctx.settings.limits.shared_stretches.contains(&d.id)
    });
    let mut jobs = Vec::new();
    let mut job_of = BTreeMap::new();
    for &f in files {
        job_of.insert(f, jobs.len());
        let file = &plan.files[f];
        jobs.extend(file.row_groups.iter().map(|&rg| (file, rg)));
    }
    let mapped: Vec<map::Mapped> = jobs
        .par_iter()
        .map_init(map::Scratch::default, |s, &(file, rg)| {
            let cpu = thread_cpu_s();
            let m = map::map_held(ctx, file, rg, s, shared);
            if let Some(ds) = mapped_ds {
                clock.mapped(ds, thread_cpu_s() - cpu);
            }
            m
        })
        .collect::<Result<_>>()?;
    let mut mains = Vec::with_capacity(mapped.len());
    let mut lines = Vec::with_capacity(mapped.len());
    // A line-only type's read and drop counts, which no main shard reports.
    let mut read = Counts::default();
    for m in mapped {
        if main.is_none() {
            read += &m.chunk.counts;
        }
        mains.push((m.chunk, m.raw));
        lines.extend(m.lines);
    }
    let shards: Vec<(&str, std::ops::Range<usize>)> = plan
        .shards
        .iter()
        .filter_map(|s| {
            let at = job_of.get(&s.file)?;
            Some((
                s.name.as_str(),
                at + s.row_groups.start..at + s.row_groups.end,
            ))
        })
        .collect();
    let (main_out, line_out) = rayon::join(
        || -> Result<Vec<(DatasetId, String, Shard)>> {
            let Some(ds) = main else {
                return Ok(Vec::new());
            };
            if shared {
                let out = shared::run(ctx, ds, &shards, mains, builder, clock, run)?;
                return Ok(out
                    .into_iter()
                    .map(|(name, w)| (ds.id, name.to_owned(), w))
                    .collect());
            }
            let chunks: Vec<chunk::Chunk> = mains.into_iter().map(|(c, _)| c).collect();
            clock.write_start.get_or_init(Instant::now);
            shards
                .par_iter()
                .map(|(name, range)| {
                    let w = write_plain(ctx, builder, clock, ds, name, &chunks[range.clone()])?;
                    Ok((ds.id, (*name).to_owned(), w))
                })
                .collect()
        },
        || -> Result<Vec<(DatasetId, String, Shard)>> {
            let Some(l) = line else {
                return Ok(Vec::new());
            };
            let out = strokes::run(ctx, l, lines, builder, clock, run)?;
            Ok(out
                .into_iter()
                .map(|(name, w)| (l.ds.id, name, w))
                .collect())
        },
    );
    let mut out = main_out?;
    let mut line_out = line_out?;
    if let Some((_, _, (c, _, _))) = line_out.first_mut() {
        *c += &read;
    }
    out.append(&mut line_out);
    Ok(out)
}

// The per-dataset stages of the report: map, shared and strokes in thread CPU seconds of their
// work, write in wall seconds of each shard's write call (which runs parallel work inside).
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

type StageTimes = BTreeMap<(DatasetId, Stage), StageTotals>;

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct StageTotals {
    seconds: f64,
    bytes: u64,
}

// Map and write overlap: map CPU is summed per row group on its thread; write is the rest of the pass.
pub(crate) struct Clock {
    start: Instant,
    map_cpu_ns: AtomicU64,
    left: AtomicUsize,
    map_end: OnceLock<(f64, u64)>,
    write_start: OnceLock<Instant>,
    // Taken once per row group, work block or shard, never per row.
    per: Mutex<StageTimes>,
}

impl Clock {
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

pub(crate) struct IngestCtx {
    pub opts: IngestOptions,
    pub settings: IngestSettings,
}

pub(crate) fn io_error(path: &Path) -> impl FnOnce(std::io::Error) -> IngestError + '_ {
    move |source| IngestError::Io {
        path: path.to_owned(),
        source,
    }
}
