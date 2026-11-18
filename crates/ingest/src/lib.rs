// The only crate that reads Parquet.

mod attrs;
mod check;
mod chunk;
mod map;
mod plan;
mod remote;
mod shared;
mod source;
mod wkb;
mod write;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Instant;

use kiln_core::report::{Run, StageReport};
use kiln_core::{BASE_LEVEL, Bbox, Counts, DatasetId, GeomKind, Resources, usage};
use kiln_settings::{IngestSettings, SettingsError};
use kiln_store::{DatasetManifest, Extent, Manifest, SourceFile, Store, StoreBuilder, StoreError};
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
        let shards = write_store(&ctx, &plan, &builder, run)?;
        let mut checks = BTreeMap::<DatasetId, u128>::new();
        let mut entries = BTreeMap::<DatasetId, Vec<_>>::new();
        let mut total = Counts::default();
        for (shard, (counts, entry, check)) in plan.shards.iter().zip(shards) {
            let ds = plan.files[shard.file].dataset.id;
            total += &counts;
            let c = checks.entry(ds).or_default();
            *c = c.wrapping_add(check);
            entries.entry(ds).or_default().extend(entry);
        }
        run.add_counts(&total);
        let mut manifest = Manifest {
            format: 0,
            engine_build: run.build(),
            release: plan.release.clone(),
            extent: opts.bbox.map_or(Extent::Planet, Extent::Bbox),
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
                    let d = DatasetManifest {
                        index: ctx.settings.dataset_code(id).expect("an enabled dataset"),
                        features: 0,
                        attributes: ctx.settings.datasets[&id].attributes.clone(),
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

// Maps and writes every shard, as many at once as the memory budget allows; returns per shard its counts, entry and check.
fn write_store(
    ctx: &IngestCtx,
    plan: &plan::IngestPlan,
    builder: &StoreBuilder,
    run: &Run,
) -> Result<Vec<(Counts, Option<kiln_store::ShardEntry>, u128)>> {
    let clock = Clock {
        start: Instant::now(),
        map_cpu_ns: AtomicU64::new(0),
        left: AtomicUsize::new(plan.shards.iter().map(|s| s.row_groups.len()).sum()),
        map_end: OnceLock::new(),
        write_start: OnceLock::new(),
    };
    let cpu_start = usage().0;
    let limits = &ctx.settings.limits;
    let shared_of = |shard: &plan::PlannedShard| {
        let id = plan.files[shard.file].dataset.id;
        (id.kind == GeomKind::Polygon && limits.shared_stretches.contains(&id)).then_some(id)
    };
    let mut shared = BTreeMap::<DatasetId, Vec<&plan::PlannedShard>>::new();
    let mut plain = Vec::new();
    for shard in &plan.shards {
        match shared_of(shard) {
            Some(id) => shared.entry(id).or_default().push(shard),
            None => plain.push(shard),
        }
    }
    // A shared dataset is held whole between map and shape.
    let held: Vec<u64> = shared
        .values()
        .map(|shards| {
            shards
                .iter()
                .flat_map(|s| {
                    let file = &plan.files[s.file];
                    file.row_groups[s.row_groups.clone()]
                        .iter()
                        .map(move |&rg| map::vertices_in(file, rg))
                })
                .sum::<u64>()
                * shared::BYTES_PER_VERTEX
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
    let shared: Vec<_> = shared.into_values().collect();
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
                        let mut counts = Counts::default();
                        chunks.iter().for_each(|c| counts += &c.counts);
                        let w = write::write_shard(
                            builder,
                            &file.dataset,
                            &shard.name,
                            &chunks,
                            ctx.opts.verify,
                        )?;
                        counts += &w.counts;
                        out.push((shard.name.as_str(), (counts, w.entry, w.check)));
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
                    while let Some(shards) = shared.get(next_shared.fetch_add(1, Ordering::Relaxed))
                    {
                        out.extend(shared::run(ctx, plan, shards, builder, &clock, run)?);
                    }
                    Ok(out)
                })
                .collect::<Result<Vec<_>>>()
        },
    );
    let mut done: Vec<_> = lanes?.into_iter().chain(shared?).flatten().collect();
    done.sort_unstable_by_key(|(name, _)| *name);
    let wall = clock.start.elapsed().as_secs_f64();
    let (cpu, peak) = usage();
    let map_cpu = clock.map_cpu_ns.load(Ordering::Relaxed) as f64 * 1e-9;
    let (map_wall, map_peak) = clock.map_end.get().copied().unwrap_or((0.0, 0));
    let write_wall = clock
        .write_start
        .get()
        .map_or(0.0, |t| wall - t.duration_since(clock.start).as_secs_f64());
    let write_cpu = (cpu - cpu_start - map_cpu).max(0.0);
    let stage = |name: &str, wall_s: f64, cpu_s: f64, peak_rss_bytes| StageReport {
        name: name.to_owned(),
        wall_s,
        cpu_s,
        cores: if wall_s > 0.0 { cpu_s / wall_s } else { 0.0 },
        peak_rss_bytes,
        bytes_written: 0,
    };
    run.add_stage(stage("ingest.map", map_wall, map_cpu, map_peak));
    run.add_stage(stage("ingest.write", write_wall, write_cpu, peak));
    Ok(done.into_iter().map(|(_, r)| r).collect())
}

// Map and write overlap: map CPU is summed per row group on its thread; write is the rest of the pass.
pub(crate) struct Clock {
    start: Instant,
    map_cpu_ns: AtomicU64,
    left: AtomicUsize,
    map_end: OnceLock<(f64, u64)>,
    write_start: OnceLock<Instant>,
}

impl Clock {
    pub fn cpu(&self, cpu_s: f64) {
        self.map_cpu_ns
            .fetch_add((cpu_s * 1e9) as u64, Ordering::Relaxed);
    }

    pub fn mapped(&self, cpu_s: f64) {
        self.cpu(cpu_s);
        if self.left.fetch_sub(1, Ordering::AcqRel) == 1 {
            let _ = self
                .map_end
                .set((self.start.elapsed().as_secs_f64(), usage().1));
        }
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
