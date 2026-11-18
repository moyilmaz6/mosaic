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
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Instant;

use kiln_core::report::{Run, StageReport};
use kiln_core::{
    BASE_LEVEL, Bbox, Counts, DatasetId, GeomKind, OvertureType, Resources, thread_cpu_s, usage,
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
        let shards = write_store(&ctx, &plan, &builder, run)?;
        let mut checks = BTreeMap::<DatasetId, u128>::new();
        let mut entries = BTreeMap::<DatasetId, Vec<_>>::new();
        let mut total = Counts::default();
        for (ds, (counts, entry, check)) in shards {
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

// Maps and writes every shard, as many at once as the memory budget allows; returns per shard its dataset, counts, entry and check.
fn write_store(
    ctx: &IngestCtx,
    plan: &plan::IngestPlan,
    builder: &StoreBuilder,
    run: &Run,
) -> Result<Vec<(DatasetId, Shard)>> {
    let clock = Clock {
        start: Instant::now(),
        map_cpu_ns: AtomicU64::new(0),
        left: AtomicUsize::new(plan.files.iter().map(|f| f.row_groups.len()).sum()),
        map_end: OnceLock::new(),
        write_start: OnceLock::new(),
    };
    let cpu_start = usage().0;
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
                        let w = write_plain(ctx, builder, ds, &shard.name, &chunks)?;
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
    Ok(done.into_iter().map(|(ds, _, r)| (ds, r)).collect())
}

fn write_plain(
    ctx: &IngestCtx,
    builder: &StoreBuilder,
    ds: &plan::MappedDataset,
    name: &str,
    chunks: &[chunk::Chunk],
) -> Result<Shard> {
    let kinds: Vec<_> = ds.attrs.iter().map(|a| a.kind).collect();
    let w = write::write_shard(builder, ds.id, &kinds, &[], name, chunks, ctx.opts.verify)?;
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
            clock.mapped(thread_cpu_s() - cpu);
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
                    let w = write_plain(ctx, builder, ds, name, &chunks[range.clone()])?;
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
