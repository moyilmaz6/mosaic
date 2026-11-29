// The only crate that reads Parquet.

mod attrs;
mod cache;
mod centre;
mod check;
mod chunk;
mod country;
mod elevation;
mod filter;
mod landcover;
mod map;
mod natural_earth;
mod plan;
mod rejoin;
mod remote;
mod shapefile;
mod shared;
mod source;
mod spill;
mod strokes;
mod tuple;
mod wkb;
mod write;
mod zip;

use std::collections::BTreeMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Instant;

use kiln_core::report::{DatasetReport, Run, StageReport};
use kiln_core::{
    BASE_LEVEL, Bbox, Budget, Counter, Counts, DataType, DatasetId, GAP_M, GeomKind, RemoveOnExit,
    Resources, Role, SPLIT_ZOOM, WorldXY, thread_cpu_s, unproject, usage,
};
use kiln_expr::Type;
use kiln_overture::LogicalSchema;
use kiln_settings::{
    AttrKind, AttributeSpec, DatasetSettings, IngestSettings, KeyColumns, SettingsError,
};
use kiln_store::{
    DatasetManifest, Extent, Manifest, ShardEntry, SourceFile, Store, StoreBuilder, StoreError,
};

use crate::cache::Cache;
use crate::chunk::{Chunk, LineChunk};
use crate::country::{Countries, Need};
use crate::filter::ClassFilter;
use crate::natural_earth::Places;
use crate::rejoin::CutEnd;
use crate::remote::Remote;
use crate::shared::{Mark, SegRec, VerRec};
use crate::source::{OpenFile, Prefetcher};
use crate::spill::{BUCKETS, Buckets, Frame, Frames};
use crate::strokes::LineShard;
use rayon::prelude::*;

pub use elevation::fetch_elevation;
pub use landcover::fetch_landcover;
pub use natural_earth::fetch_natural_earth;
pub use remote::{Release, latest_release};

#[derive(Clone, Debug, PartialEq)]
pub struct IngestOptions {
    pub source: Source,
    pub store: PathBuf,
    // None = the whole source.
    pub bbox: Option<Bbox>,
    // Checked by `load_settings`, possibly narrowed to what a profile reads.
    pub settings: IngestSettings,
    pub cache: bool,
    // Read the store back and compare its checksum with the chunks'.
    pub verify: bool,
    pub resources: Resources,
    // The folder of the land cover files, read when the settings hold `daylight_landcover.polygon`.
    pub landcover: PathBuf,
    // The folder of the Natural Earth archives, read when the settings hold `natural_earth.polygon` or a
    // `natural_earth` column.
    pub natural_earth: PathBuf,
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
    #[error("elevation {url}: {message}")]
    Elevation { url: String, message: String },
    // A file of a second source (`[ingest] <key>`) missing, unfetchable or unreadable.
    #[error("[ingest] {key}: {at}: {message}")]
    Source {
        key: &'static str,
        at: String,
        message: String,
    },
    #[error("{0}")]
    Data(String),
}

pub type Result<T, E = IngestError> = std::result::Result<T, E>;

// The tuple fields a centre line dataset derives, after its source's.
const SPLIT: (&str, AttrKind) = (SPLIT_ZOOM, AttrKind::Int);
const GAP: (&str, AttrKind) = (GAP_M, AttrKind::Float);

// A written shard's counts, entry (None when it holds nothing) and check.
pub(crate) type Shard = (Counts, Option<ShardEntry>, u128);

// The ingest settings at `path` (None = the embedded default), every dataset's key, `where` and
// centre classes checked against the Overture vocabulary.
pub fn load_settings(path: Option<&Path>) -> Result<IngestSettings, SettingsError> {
    IngestSettings::load_with(path, |settings| {
        for (&id, ds) in &settings.datasets {
            let schema = filter::keyed(id, ds)?;
            if let Some(source) = &ds.filter {
                ClassFilter::compile(schema, source)
                    .map_err(|e| format!("dataset.\"{id}\".where: {e}"))?;
            }
            if let Some(centre) = &ds.centre {
                let key = format!("dataset.\"{id}\".centre");
                if schema.spec().divided.is_none() {
                    return Err(format!(
                        "{key}: {} has no one-way rules to pair the sides of a road by",
                        schema.spec().name
                    ));
                }
                for class in centre.classes.keys() {
                    schema
                        .check("class", class)
                        .map_err(|e| format!("{key}.classes: {e}"))?;
                }
                let listed = ds.attributes.iter().chain(&ds.range_attributes);
                if let Some(a) = listed
                    .map(|a| a.path.as_str())
                    .find(|p| [SPLIT_ZOOM, GAP_M].contains(p))
                {
                    return Err(format!(
                        "dataset.\"{id}\": `{a}` is derived for centre lines, not read from the source"
                    ));
                }
            }
            for a in ds.attributes.iter().chain(&ds.range_attributes) {
                let ty = match a.kind.stored() {
                    AttrKind::Bool => Type::Bool,
                    AttrKind::Int => Type::Int,
                    AttrKind::Float => Type::Float,
                    AttrKind::StringList => Type::StrList,
                    AttrKind::StringMap => Type::StrMap,
                    _ => Type::Str,
                };
                kiln_overture::check_column(schema.spec(), &a.path, ty)
                    .map_err(|e| format!("dataset.\"{id}\": {e}"))?;
            }
            check_ancestors(id, ds, schema)?;
            if ds.label && id.ty == DataType::DaylightLandcover {
                return Err(format!(
                    "dataset.\"{id}\".label: {} has no label points",
                    id.ty.name()
                ));
            }
            if ds.label_only && id.ty.is_overture() {
                return Err(format!(
                    "dataset.\"{id}\".label_only: {} stores its label points with its polygons",
                    id.ty.name()
                ));
            }
        }
        Ok(())
    })
}

fn check_ancestors(
    id: DatasetId,
    ds: &DatasetSettings,
    schema: LogicalSchema,
) -> Result<(), String> {
    let spec = schema.spec();
    let own = kiln_overture::ancestors(spec);
    if let Some(a) = ds.ancestors.iter().find(|a| !own.contains(&a.as_str())) {
        let hint = if spec.columns.iter().any(|c| c.path == a) {
            format!("{} has its own `{a}`; list it in `attributes`", spec.name)
        } else if own.is_empty() {
            format!("{} has no ancestors", spec.name)
        } else {
            format!("{} has {}", spec.name, own.join(", "))
        };
        return Err(format!(
            "dataset.\"{id}\".ancestors: `{a}` is not an ancestor: {hint}"
        ));
    }
    let places = kiln_overture::ne_place(spec);
    if let Some(a) = ds
        .natural_earth
        .iter()
        .find(|a| places.iter().all(|(p, _)| p != a))
    {
        let hint = if places.is_empty() {
            format!("{} has none", spec.name)
        } else {
            let names: Vec<&str> = places.iter().map(|(p, _)| *p).collect();
            format!("{} has {}", spec.name, names.join(", "))
        };
        return Err(format!(
            "dataset.\"{id}\".natural_earth: `{a}` is not a Natural Earth column: {hint}"
        ));
    }
    let attributes = ds.attributes.iter().chain(&ds.range_attributes);
    let names = schema
        .key()
        .map(|k| ("the key", k))
        .into_iter()
        .chain(attributes.map(|a| ("attributes", a.path.as_str())))
        .chain(ds.ancestors.iter().map(|a| ("ancestors", a.as_str())))
        .chain(
            ds.natural_earth
                .iter()
                .map(|a| ("natural_earth", a.as_str())),
        );
    let mut seen: Vec<(&str, &str)> = Vec::new();
    for (group, name) in names {
        let clash = seen.iter().find(|&&(g, n)| {
            n == name && (g != group || matches!(g, "ancestors" | "natural_earth"))
        });
        if let Some(&(first, _)) = clash {
            let clash = match (first, group) {
                ("attributes", "ancestors") => "is in both attributes and ancestors; drop it from attributes, as an ancestor it holds the chosen hierarchy's value".to_owned(),
                _ if first == group => format!("is listed twice in {group}"),
                _ => format!("is in both {first} and {group}"),
            };
            return Err(format!("dataset.\"{id}\": `{name}` {clash}"));
        }
        seen.push((group, name));
    }
    Ok(())
}

// Plan, then map and write shard by shard; the manifest last.
pub fn run(opts: &IngestOptions, run: &mut Run) -> Result<()> {
    let cache = match (&opts.source, opts.cache) {
        (_, false) => None,
        (Source::Dir(_), true) => {
            run.add_note("cache: a local source is read in place, not cached".to_owned());
            None
        }
        (Source::Url(_), true) => {
            let dir = opts.resources.cache_dir.as_deref().ok_or_else(|| {
                IngestError::Data("`cache = true` needs resources.cache_dir".to_owned())
            })?;
            Some(Cache::open(dir, &plan::release(&opts.source))?)
        }
    };
    let mut ctx = IngestCtx {
        opts: opts.clone(),
        remote: Arc::new(Remote::new(cache)),
        countries: None,
        places: None,
    };
    let plan = {
        let _stage = run.stage("ingest.plan");
        plan::build(&ctx, run)?
    };
    if plan.countries != Need::None {
        let _stage = run.stage("ingest.countries");
        ctx.countries = Some(Countries::load(&ctx, run, plan.countries == Need::Areas)?);
    }
    let settings = &opts.settings.datasets;
    if settings.values().any(|ds| !ds.natural_earth.is_empty()) {
        let _stage = run.stage("ingest.natural_earth.places");
        ctx.places = Some(Places::load(&opts.natural_earth)?);
    }
    if plan.release != kiln_overture::RELEASE {
        run.add_note(format!(
            "release {:?}: `where` class and subtype names were checked against the vocabulary of {}",
            plan.release,
            kiln_overture::RELEASE
        ));
    }
    let datasets: Vec<DatasetId> = plan.absent.keys().copied().collect();
    let builder = StoreBuilder::create(&opts.store, &datasets)?;
    let (mut shards, mut times) = write_store(&ctx, &plan, &builder, run)?;
    let mut landcover_sources = Vec::new();
    if let Some(ds) = &plan.landcover {
        let _stage = run.stage("ingest.landcover");
        let w = landcover::write(&ctx, ds, &builder)?;
        shards.push((ds.id, w.shard));
        times.extend(w.times);
        landcover_sources = w.sources;
    }
    let mut natural_earth_sources = Vec::new();
    if let Some((polygon, label)) = &plan.natural_earth {
        let _stage = run.stage("ingest.natural_earth");
        let w = natural_earth::write(&ctx, polygon.as_ref(), label.as_ref(), &builder)?;
        shards.extend(w.shards);
        times.extend(w.times);
        natural_earth_sources = w.sources;
    }
    if let Some(places) = &ctx.places {
        run.add_note(places.note(opts.bbox));
        natural_earth_sources.push(places.source.clone());
    }
    let remote = &ctx.remote;
    if let (Some(cache), Some(dir)) = (&remote.cache, &opts.resources.cache_dir) {
        if let Some(e) = cache.failed() {
            run.add_note(format!("cache: {e}; caching stopped there"));
        }
        run.add_disk(dir, cache.size());
    }
    {
        let mut checks = BTreeMap::<DatasetId, u128>::new();
        let mut entries = BTreeMap::<DatasetId, Vec<_>>::new();
        let mut per = BTreeMap::<DatasetId, Counts>::new();
        let mut total = Counts::default();
        total[Counter::SourceBytesNetwork] = remote.network.load(Ordering::Relaxed);
        total[Counter::SourceBytesCache] = remote.cached.load(Ordering::Relaxed);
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
            limits: ctx.opts.settings.limits.clone(),
            sources: plan
                .files
                .iter()
                .map(|f| SourceFile {
                    path: f.open.file.location.name(),
                    bytes: f.open.file.bytes,
                })
                .chain(landcover_sources)
                .chain(natural_earth_sources)
                .collect(),
            datasets: plan
                .absent
                .iter()
                .map(|(&id, absent)| {
                    let s = &ctx.opts.settings.datasets[&id.source()];
                    // A line dataset's attributes are its tuple fields, with centre lines then the derived ones.
                    let ranged = s
                        .range_attributes
                        .iter()
                        .filter(|_| id.kind == GeomKind::Line);
                    let derived = match (id.role, &s.centre) {
                        (Role::Centre, _) => &[SPLIT, GAP][..],
                        (Role::Native, Some(_)) if id.kind == GeomKind::Line => &[SPLIT][..],
                        _ => &[],
                    };
                    let [subtype, class] = plan.keys[&id.ty].map(|p| Some(p.to_owned()));
                    let ancestors = s.ancestors.iter().map(|a| AttributeSpec {
                        path: a.clone(),
                        kind: AttrKind::String,
                    });
                    let places = s.natural_earth.iter().filter_map(|a| {
                        let (_, kind) = natural_earth::place_column(a)?;
                        Some(AttributeSpec {
                            path: a.clone(),
                            kind,
                        })
                    });
                    let d = DatasetManifest {
                        features: 0,
                        attributes: s
                            .attributes
                            .iter()
                            .cloned()
                            .chain(ancestors)
                            .chain(places)
                            .chain(ranged.cloned())
                            .chain(derived.iter().map(|&(path, kind)| AttributeSpec {
                                path: path.to_owned(),
                                kind,
                            }))
                            .collect(),
                        key: KeyColumns { subtype, class },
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
    }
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

// Peak bytes a held row-group job holds per estimated raw vertex (map::vertices_in).
const HELD_BYTES_PER_VERTEX: u64 = 64; // ph
const SEG_BYTES: u64 = size_of::<SegRec>() as u64;
const VER_BYTES: u64 = size_of::<VerRec>() as u64;
// Peak bytes a plain shard job holds per uncompressed input byte of its row groups.
const PLAIN_BYTES_PER_INPUT_BYTE: u64 = 3; // ph

fn plain_bytes(plan: &plan::IngestPlan, shard: &plan::PlannedShard) -> u64 {
    let file = &plan.files[shard.file];
    let groups = file.open.row_groups();
    file.row_groups[shard.row_groups.clone()]
        .iter()
        .map(|&rg| groups[rg].total_byte_size().max(0) as u64)
        .sum::<u64>()
        * PLAIN_BYTES_PER_INPUT_BYTE
}

fn held_bytes(plan: &plan::IngestPlan, h: &Held, index: usize) -> u64 {
    let (f, rg) = h.rgs[index];
    map::vertices_in(&plan.files[f], rg) * HELD_BYTES_PER_VERTEX
}

// Bytes of remote row groups read ahead of their readers, at most this share of the memory budget.
const PREFETCH_BYTES: u64 = 512 << 20;
const PREFETCH_SHARE: u64 = 8;

pub(crate) fn prefetch_bytes<'a>(
    memory: u64,
    mut files: impl Iterator<Item = &'a OpenFile>,
) -> u64 {
    if files.any(|f| f.http().is_some()) {
        PREFETCH_BYTES.min(memory / PREFETCH_SHARE)
    } else {
        0
    }
}

fn read_order(
    budget: &Budget,
    plan: &plan::IngestPlan,
    held: &[Held],
    plain: &[usize],
) -> Vec<(usize, usize)> {
    let jobs: Vec<(usize, usize)> = (0..held.len())
        .flat_map(|g| (0..held[g].rgs.len()).map(move |i| (g, i)))
        .collect();
    let costs: Vec<u64> = jobs
        .iter()
        .map(|&(g, i)| held_bytes(plan, &held[g], i))
        .collect();
    let shard_costs: Vec<u64> = plain
        .iter()
        .map(|&s| plain_bytes(plan, &plan.shards[s]))
        .collect();
    let mut held_rgs = budget.order(&costs).into_iter().map(|j| {
        let (g, i) = jobs[j];
        held[g].rgs[i]
    });
    let mut plain_rgs = budget.order(&shard_costs).into_iter().flat_map(|j| {
        let shard = &plan.shards[plain[j]];
        plan.files[shard.file].row_groups[shard.row_groups.clone()]
            .iter()
            .map(move |&rg| (shard.file, rg))
    });
    let mut order = Vec::new();
    loop {
        match (held_rgs.next(), plain_rgs.next()) {
            (None, None) => return order,
            (a, b) => order.extend(a.into_iter().chain(b)),
        }
    }
}

// The files of one type with a shared polygon or a line dataset, each row group mapped once into work files.
struct Held<'p> {
    mains: &'p [plan::MappedDataset],
    line: Option<&'p plan::LineDataset>,
    // The main whose rings share stretches.
    shared: Option<usize>,
    // Group numbering: (plan file, row group), files in plan order.
    rgs: Vec<(usize, usize)>,
    // The main datasets' shards: name and range of group numbering.
    shards: Vec<(&'p str, Range<usize>)>,
    chunks: Frames,
    lines: Frames,
    marks: Frames,
    segs: Option<Buckets>,
    verify: Option<Buckets>,
    // Bytes of line frames read across all line shards.
    lines_read: AtomicU64,
    // Points some ring of the main dataset passes more than once.
    touches: Mutex<Vec<u64>>,
    // The line dataset's centre line matching, over all its shards.
    centre: Mutex<centre::Tally>,
    cut_ends: Mutex<BTreeMap<DatasetId, Vec<CutEnd>>>,
}

impl Held<'_> {
    fn shared_id(&self) -> DatasetId {
        self.mains[self.shared.expect("a shared group has a shared main")].id
    }
}

// A held row group in the work files and the bytes each frame decodes to; joins: its lines' (join cell, vertices);
// counts: its line dataset's, reported once.
#[derive(Default)]
struct HeldRg {
    // Per main dataset.
    chunks: Vec<(Frame, u64)>,
    lines: Option<Frame>,
    lines_bytes: u64,
    joins: Vec<(u32, u64)>,
    counts: Counts,
}

#[derive(Clone, Copy)]
enum WriteJob {
    Main {
        group: usize,
        shard: usize,
        main: usize,
    },
    Line {
        group: usize,
        shard: usize,
    },
}

// Maps and writes every shard in budgeted phases (map, twins, write, verify); dataset-level counts as one entry per dataset.
fn write_store(
    ctx: &IngestCtx,
    plan: &plan::IngestPlan,
    builder: &StoreBuilder,
    run: &Run,
) -> Result<(Vec<(DatasetId, Shard)>, StageTimes)> {
    let clock = Clock::new(plan.files.iter().map(|f| f.row_groups.len()).sum());
    let cpu_start = usage().cpu_s();
    let memory = ctx.opts.resources.memory_mb() << 20;
    let spill = ctx
        .opts
        .resources
        .work_dir
        .as_deref()
        .unwrap_or(&ctx.opts.store)
        .join(".spill");
    remove_dir(&spill)?;
    let _spill_guard = RemoveOnExit::new(spill.clone());
    std::fs::create_dir_all(&spill).map_err(io_error(&spill))?;
    let (held, is_held) = held_groups(ctx, plan, &spill)?;
    let plain: Vec<usize> = (0..plan.shards.len())
        .filter(|&s| !is_held[plan.shards[s].file])
        .collect();
    let reserved = prefetch_bytes(memory, plan.files.iter().map(|f| &f.open));
    let countries = ctx.countries.as_ref().map_or(0, Countries::bytes);
    let budget = Budget::new(memory.saturating_sub(reserved + countries));
    let io = Prefetcher::new(
        read_order(&budget, plan, &held, &plain),
        |f| (&plan.files[f].open, &plan.files[f].mask),
        reserved,
    );
    // Plain shards share the budget with the held phases instead of waiting at their barriers.
    let (plain, held_done) = std::thread::scope(|s| {
        let plain = s.spawn(|| {
            budget.each(
                &plain,
                |&i| plain_bytes(plan, &plan.shards[i]),
                |&i| map_plain(ctx, plan, builder, &clock, &io, &plan.shards[i]),
            )
        });
        let held_done = write_held_types(ctx, plan, builder, run, &budget, &clock, &io, &held);
        let plain = plain
            .join()
            .unwrap_or_else(|e| std::panic::resume_unwind(e));
        (plain, held_done)
    });
    let mut done = held_done?;
    done.extend(plain?.into_iter().flatten());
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
    let times = clock.into_times();
    Ok((done.into_iter().map(|(ds, _, r)| (ds, r)).collect(), times))
}

// The held types' phases (map, twins, write, verify), each one `each`; dataset-level counts as one entry per dataset.
#[expect(clippy::too_many_arguments)]
fn write_held_types(
    ctx: &IngestCtx,
    plan: &plan::IngestPlan,
    builder: &StoreBuilder,
    run: &Run,
    budget: &Budget,
    clock: &Clock,
    io: &Prefetcher,
    held: &[Held],
) -> Result<Vec<(DatasetId, String, Shard)>> {
    let mut done: Vec<(DatasetId, String, Shard)> = Vec::new();
    let mut per_ds = BTreeMap::<DatasetId, Counts>::new();
    let jobs: Vec<(usize, usize)> = (0..held.len())
        .flat_map(|g| (0..held[g].rgs.len()).map(move |i| (g, i)))
        .collect();
    let stage = run.stage("ingest.held.map");
    let mapped = budget.each_with(
        &jobs,
        |&(g, i)| held_bytes(plan, &held[g], i),
        map::Scratch::default,
        |s, &(g, i)| map_held(ctx, plan, &held[g], i, s, clock, io),
    )?;
    let mut rgs: Vec<Vec<HeldRg>> = held
        .iter()
        .map(|h| Vec::with_capacity(h.rgs.len()))
        .collect();
    for (&(g, _), r) in jobs.iter().zip(mapped) {
        if let Some(l) = held[g].line {
            *per_ds.entry(l.ds.id).or_default() += &r.counts;
        }
        rgs[g].push(r);
    }
    drop(stage);

    let stage = run.stage("ingest.held.twins");
    let twin_jobs: Vec<(usize, usize)> = (0..held.len())
        .filter(|&g| held[g].segs.is_some())
        .flat_map(|g| (0..BUCKETS).map(move |b| (g, b)))
        .collect();
    let touches: Vec<shared::Touches> = held
        .iter()
        .map(|h| {
            let mut t = h.touches.lock().unwrap_or_else(PoisonError::into_inner);
            shared::Touches::new(std::mem::take(&mut *t))
        })
        .collect();
    let twinned = budget.each(
        &twin_jobs,
        |&(g, b)| held[g].segs.as_ref().map_or(0, |s| s.records(b)) * SEG_BYTES * 3,
        |&(g, b)| twin_bucket(&held[g], b, &touches[g], clock),
    )?;
    let mut marks: Vec<Vec<Vec<Frame>>> = held
        .iter()
        .map(|h| vec![Vec::new(); h.shards.len()])
        .collect();
    for (&(g, _), (n, frames)) in twin_jobs.iter().zip(twinned) {
        per_ds.entry(held[g].shared_id()).or_default()[Counter::SharedSegments] += n;
        for (shard, f) in frames {
            marks[g][shard].push(f);
        }
    }
    drop(stage);

    let stage = run.stage("ingest.held.write");
    let shard_bytes = ctx.opts.settings.store.shard_bytes;
    let cuts: Vec<Vec<LineShard>> = held
        .iter()
        .zip(&rgs)
        .map(|(h, rgs)| match h.line {
            Some(_) => {
                let hists: Vec<&[(u32, u64)]> = rgs.iter().map(|r| r.joins.as_slice()).collect();
                strokes::cut(&hists, shard_bytes)
            }
            None => Vec::new(),
        })
        .collect();
    let mut write_jobs = Vec::new();
    for (group, h) in held.iter().enumerate() {
        for main in 0..h.mains.len() {
            write_jobs.extend((0..h.shards.len()).map(|shard| WriteJob::Main {
                group,
                shard,
                main,
            }));
        }
        write_jobs.extend((0..cuts[group].len()).map(|shard| WriteJob::Line { group, shard }));
    }
    let written = budget.each(
        &write_jobs,
        |&job| match job {
            WriteJob::Main { group, shard, main } => {
                let range = held[group].shards[shard].1.clone();
                rgs[group][range]
                    .iter()
                    .map(|r| r.chunks[main].1)
                    .sum::<u64>()
                    * 4
            }
            WriteJob::Line { group, shard } => {
                let s = &cuts[group][shard];
                s.vertices * strokes::BYTES_PER_VERTEX
                    + s.rgs
                        .iter()
                        .map(|&i| rgs[group][i].lines_bytes)
                        .sum::<u64>()
            }
        },
        |&job| match job {
            WriteJob::Main { group, shard, main } => write_held(
                ctx,
                builder,
                clock,
                &held[group],
                &rgs[group],
                &marks[group][shard],
                shard,
                main,
            )
            .map(|w| vec![w]),
            WriteJob::Line { group, shard } => write_lines(
                ctx,
                builder,
                clock,
                &held[group],
                &rgs[group],
                &cuts[group],
                shard,
            ),
        },
    )?;
    done.extend(written.into_iter().flatten());
    drop(stage);

    let stage = run.stage("ingest.held.chain");
    let limits = &ctx.opts.settings.limits;
    let cos_limit = kiln_math::cos(limits.stroke_max_deflection_deg.to_radians());
    let at: BTreeMap<(DatasetId, String), usize> = (0..done.len())
        .map(|i| ((done[i].0, done[i].1.clone()), i))
        .collect();
    for (g, h) in held.iter().enumerate() {
        let ends = std::mem::take(&mut *h.cut_ends.lock().unwrap_or_else(PoisonError::into_inner));
        for (id, mut ends) in ends {
            let start = Instant::now();
            let r = rejoin::rejoin(&mut ends, cos_limit);
            for (shard, base, delta) in rejoin::patch(builder, id, &cuts[g], &r)? {
                let (_, _, (_, entry, check)) =
                    &mut done[at[&(id, cuts[g][shard as usize].name.clone())]];
                entry.as_mut().expect("a patched shard was written").base = base;
                *check = check.wrapping_add(delta);
            }
            let cut = per_ds.get(&id.source()).map_or(0, |c| c[Counter::LineCuts]);
            let counts = per_ds.entry(id).or_default();
            counts[Counter::StrokesRejoined] += r.rejoined;
            counts[Counter::LineBorderEnds] += r.unpaired;
            run.add_note(format!(
                "{id}: {cut} join-cell cuts, {} strokes rejoined, {} border ends unpaired; rejoin {:.3} s",
                r.rejoined,
                r.unpaired,
                start.elapsed().as_secs_f64()
            ));
        }
    }
    drop(stage);

    let stage = run.stage("ingest.held.verify");
    let verify_jobs: Vec<(usize, usize)> = (0..held.len())
        .filter(|&g| held[g].verify.is_some())
        .flat_map(|g| (0..BUCKETS).map(move |b| (g, b)))
        .collect();
    let checked = budget.each(
        &verify_jobs,
        |&(g, b)| held[g].verify.as_ref().map_or(0, |v| v.records(b)) * VER_BYTES,
        |&(g, b)| -> Result<u64> {
            let bytes = held[g]
                .verify
                .as_ref()
                .expect("a verify job has records")
                .read(b)?;
            let mut recs = vec![bytemuck::Zeroable::zeroed(); bytes.len() / VER_BYTES as usize];
            bytemuck::cast_slice_mut::<VerRec, u8>(&mut recs).copy_from_slice(&bytes);
            Ok(shared::mismatches(&mut recs))
        },
    )?;
    let mut mismatches = vec![0u64; held.len()];
    for (&(g, _), n) in verify_jobs.iter().zip(checked) {
        mismatches[g] += n;
    }
    for (g, h) in held.iter().enumerate().filter(|(_, h)| h.verify.is_some()) {
        let id = h.shared_id();
        let counts = per_ds.entry(id).or_default();
        counts[Counter::SharedMismatches] = mismatches[g];
        let line = format!(
            "{id}: {} twin segments, {} keep-zoom mismatches",
            counts[Counter::SharedSegments],
            mismatches[g]
        );
        if mismatches[g] > 0 {
            return Err(IngestError::Verify(line));
        }
        run.add_note(format!("verify {line}"));
    }
    drop(stage);
    for (g, h) in held.iter().enumerate() {
        let Some(l) = h.line else { continue };
        let id = l.ds.id;
        let vertices_in = per_ds.get(&id).map_or(0, |c| c[Counter::LineVerticesIn]);
        let cpu = clock.seconds(id, Stage::Strokes);
        run.add_note(format!(
            "{id}: {vertices_in} line vertices; strokes {cpu:.3} CPU s, {:.0} ns per line vertex",
            cpu * 1e9 / vertices_in.max(1) as f64
        ));
        let read = h.lines_read.load(Ordering::Relaxed);
        let total: u64 = rgs[g].iter().filter_map(|r| r.lines).map(|f| f.len).sum();
        run.add_note(format!(
            "{id}: line frames read {read} of {total} bytes ({:.2}x)",
            read as f64 / total.max(1) as f64
        ));
        if let Some(plan) = &l.centre {
            let tally = h.centre.lock().unwrap_or_else(PoisonError::into_inner);
            for (class, t) in &tally.0 {
                let zooms: Vec<String> = t.zooms.iter().map(|(z, n)| format!("z{z} {n}")).collect();
                run.add_note(format!(
                    "{}: {class}: {} stretches, {:.1} of {:.1} km one-way matched ({:.0}%); split zoom {}",
                    plan.id,
                    t.runs,
                    t.matched_m / 1000.0,
                    t.oneway_m / 1000.0,
                    100.0 * t.matched_m / t.oneway_m.max(1.0),
                    zooms.join(", ")
                ));
            }
        }
    }
    done.extend(
        per_ds
            .into_iter()
            .map(|(ds, c)| (ds, String::new(), (c, None, 0))),
    );
    Ok(done)
}

fn remove_dir(dir: &Path) -> Result<()> {
    match std::fs::remove_dir_all(dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io_error(dir)(e)),
        _ => Ok(()),
    }
}

// The held types in type order, their work files in `spill`; and per plan file whether it is held.
fn held_groups<'p>(
    ctx: &IngestCtx,
    plan: &'p plan::IngestPlan,
    spill: &Path,
) -> Result<(Vec<Held<'p>>, Vec<bool>)> {
    let limits = &ctx.opts.settings.limits;
    let shared_main = |file: &plan::PlannedFile| {
        file.mains
            .iter()
            .position(|d| d.id.kind == GeomKind::Polygon && limits.shared_stretches.contains(&d.id))
    };
    let mut groups = BTreeMap::<DataType, Vec<usize>>::new();
    let mut is_held = vec![false; plan.files.len()];
    for (f, file) in plan.files.iter().enumerate() {
        if file.line.is_some() || shared_main(file).is_some() {
            groups.entry(file.open.file.ty).or_default().push(f);
            is_held[f] = true;
        }
    }
    let held = groups
        .into_values()
        .enumerate()
        .map(|(g, files)| {
            let first = &plan.files[files[0]];
            let shared = shared_main(first);
            let mut rgs = Vec::new();
            let mut at = BTreeMap::new();
            for &f in &files {
                at.insert(f, rgs.len());
                rgs.extend(plan.files[f].row_groups.iter().map(|&rg| (f, rg)));
            }
            let shards = plan
                .shards
                .iter()
                .filter_map(|s| {
                    let at = at.get(&s.file)?;
                    Some((
                        s.name.as_str(),
                        at + s.row_groups.start..at + s.row_groups.end,
                    ))
                })
                .collect();
            let path = |what: &str| spill.join(format!("{g}.{what}"));
            Ok(Held {
                mains: &first.mains,
                line: first.line.as_ref(),
                shared,
                rgs,
                shards,
                chunks: Frames::create(&path("chunks"))?,
                lines: Frames::create(&path("lines"))?,
                marks: Frames::create(&path("marks"))?,
                segs: shared.map(|_| Buckets::create(&path("segs"))).transpose()?,
                lines_read: AtomicU64::new(0),
                touches: Mutex::default(),
                centre: Mutex::default(),
                cut_ends: Mutex::default(),
                verify: shared
                    .filter(|_| ctx.opts.verify)
                    .map(|_| Buckets::create(&path("verify")))
                    .transpose()?,
            })
        })
        .collect::<Result<_>>()?;
    Ok((held, is_held))
}

// One shard of a plain file: mapped once, written once per main dataset.
fn map_plain(
    ctx: &IngestCtx,
    plan: &plan::IngestPlan,
    builder: &StoreBuilder,
    clock: &Clock,
    io: &Prefetcher,
    shard: &plan::PlannedShard,
) -> Result<Vec<(DatasetId, String, Shard)>> {
    let file = &plan.files[shard.file];
    let rgs = &file.row_groups[shard.row_groups.clone()];
    let per = map::map_row_groups(ctx, file, rgs, |rg| io.take(shard.file, rg), clock)?;
    clock.write_start.get_or_init(Instant::now);
    file.mains
        .iter()
        .zip(per)
        .map(|(ds, chunks)| {
            let w = write_plain(ctx, builder, clock, ds, &shard.name, &chunks)?;
            Ok((ds.id, shard.name.clone(), w))
        })
        .collect()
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
        write::write_shard(
            builder,
            ds.id,
            &kinds,
            &[],
            name,
            chunks,
            ctx.opts.verify,
            &[],
        )
    })?;
    let mut counts = w.counts;
    chunks.iter().for_each(|c| counts += &c.counts);
    Ok((counts, w.entry, w.check))
}

// One held row group read once: its main chunks and line records into the work files, its ring segments into buckets.
fn map_held(
    ctx: &IngestCtx,
    plan: &plan::IngestPlan,
    h: &Held,
    index: usize,
    s: &mut map::Scratch,
    clock: &Clock,
    io: &Prefetcher,
) -> Result<HeldRg> {
    let (f, rg) = h.rgs[index];
    let file = &plan.files[f];
    let fetched = io.take(f, rg)?;
    let cpu = thread_cpu_s();
    let map::Mapped { chunks, raw, lines } =
        map::map_row_group(ctx, file, rg, fetched, s, h.shared.is_some())?;
    // One pass maps every dataset of a type: its time goes to the file's lead.
    clock.mapped(file.lead(), thread_cpu_s() - cpu);
    let mut out = HeldRg::default();
    if let Some(segs) = &h.segs {
        let cpu = thread_cpu_s();
        let touches = shared::spill_segments(&raw, index as u32, segs)?;
        if !touches.is_empty() {
            h.touches
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .extend(touches);
        }
        clock.cpu(h.shared_id(), Stage::Shared, thread_cpu_s() - cpu);
    }
    let mut buf = Vec::new();
    for (main, chunk) in chunks.iter().enumerate() {
        let raw = (h.shared == Some(main)).then_some(&raw);
        buf.clear();
        chunk.encode(raw, &mut buf);
        let bytes = chunk.bytes() + raw.map_or(0, map::Raw::bytes);
        out.chunks.push((h.chunks.append(&buf)?, bytes));
    }
    drop((chunks, raw));
    if let Some(lc) = lines {
        out.counts += &lc.counts;
        if !lc.lines.is_empty() {
            out.joins = strokes::histogram(&lc);
            buf.clear();
            lc.encode(&mut buf);
            out.lines = Some(h.lines.append(&buf)?);
            out.lines_bytes = lc.bytes();
        }
    }
    Ok(out)
}

// One bucket's twins: their count and, per main shard with marks, the frame of them.
fn twin_bucket(
    h: &Held,
    b: usize,
    touches: &shared::Touches,
    clock: &Clock,
) -> Result<(u64, Vec<(usize, Frame)>)> {
    let bytes = h
        .segs
        .as_ref()
        .expect("a shared group has segments")
        .read(b)?;
    let cpu = thread_cpu_s();
    let segs = shared::get_segs(&bytes);
    drop(bytes);
    let (twins, marks) = shared::twins(&segs, touches);
    drop(segs);
    clock.cpu(h.shared_id(), Stage::Shared, thread_cpu_s() - cpu);
    let shard_of = |m: &Mark| h.shards.partition_point(|(_, r)| r.end <= m.rg as usize);
    let (mut out, mut buf) = (Vec::new(), Vec::new());
    for run in marks.chunk_by(|x, y| shard_of(x) == shard_of(y)) {
        buf.clear();
        shared::put_marks(&mut buf, run);
        out.push((shard_of(&run[0]), h.marks.append(&buf)?));
    }
    Ok((twins, out))
}

// One shard of a held type's main dataset: its chunks decoded, shaped from its marks when shared, and written.
#[expect(clippy::too_many_arguments)]
fn write_held(
    ctx: &IngestCtx,
    builder: &StoreBuilder,
    clock: &Clock,
    h: &Held,
    rgs: &[HeldRg],
    marks: &[Frame],
    shard: usize,
    main: usize,
) -> Result<(DatasetId, String, Shard)> {
    clock.write_start.get_or_init(Instant::now);
    let (name, range) = &h.shards[shard];
    let ds = &h.mains[main];
    let raws = rgs[range.clone()]
        .par_iter()
        .map(|r| Ok(Chunk::decode(&h.chunks.read(r.chunks[main].0)?)))
        .collect::<Result<Vec<_>>>()?;
    let chunks = if h.shared == Some(main) {
        let mut all: Vec<Mark> = Vec::new();
        for &f in marks {
            shared::get_marks(&h.marks.read(f)?, &mut all);
        }
        all.sort_unstable_by_key(|m| (m.rg, m.vertex));
        let limits = &ctx.opts.settings.limits;
        shared::shape(
            limits,
            ds,
            range.start,
            raws,
            &all,
            h.verify.as_ref(),
            clock,
        )?
    } else {
        raws.into_iter().map(|(c, _)| c).collect()
    };
    let w = write_plain(ctx, builder, clock, ds, name, &chunks)?;
    Ok((ds.id, (*name).to_owned(), w))
}

fn write_lines(
    ctx: &IngestCtx,
    builder: &StoreBuilder,
    clock: &Clock,
    h: &Held,
    rgs: &[HeldRg],
    shards: &[LineShard],
    shard: usize,
) -> Result<Vec<(DatasetId, String, Shard)>> {
    clock.write_start.get_or_init(Instant::now);
    let s = &shards[shard];
    let l = h.line.expect("a line shard has a line dataset");
    let chunks = s
        .rgs
        .par_iter()
        .map(|&i| {
            let f = rgs[i].lines.expect("a row group with join cells has lines");
            h.lines_read.fetch_add(f.len, Ordering::Relaxed);
            Ok(LineChunk::decode(&h.lines.read(f)?))
        })
        .collect::<Result<Vec<_>>>()?;
    let strokes::Written {
        shards,
        tally,
        cut_ends,
    } = strokes::run(ctx, l, chunks, s.joins.clone(), &s.name, builder, clock)?;
    if let Some(tally) = tally {
        h.centre
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .add(&tally);
    }
    let mut held = h.cut_ends.lock().unwrap_or_else(PoisonError::into_inner);
    for (id, ends) in cut_ends {
        let ends = ends.into_iter().map(|e| CutEnd {
            shard: shard as u32,
            ..e
        });
        held.entry(id).or_default().extend(ends);
    }
    drop(held);
    Ok(shards
        .into_iter()
        .map(|(id, w)| (id, s.name.clone(), w))
        .collect())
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
    fn new(row_groups: usize) -> Clock {
        Clock {
            start: Instant::now(),
            map_cpu_ns: AtomicU64::new(0),
            left: AtomicUsize::new(row_groups),
            map_end: OnceLock::new(),
            write_start: OnceLock::new(),
            per: Mutex::new(BTreeMap::new()),
        }
    }

    fn into_times(self) -> StageTimes {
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

    fn seconds(&self, ds: DatasetId, stage: Stage) -> f64 {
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

pub(crate) struct IngestCtx {
    pub opts: IngestOptions,
    pub remote: Arc<Remote>,
    pub countries: Option<Countries>,
    pub places: Option<Places>,
}

pub(crate) fn io_error(path: &Path) -> impl FnOnce(std::io::Error) -> IngestError + '_ {
    move |source| IngestError::Io {
        path: path.to_owned(),
        source,
    }
}
