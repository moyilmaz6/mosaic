// The only crate that reads Parquet.

mod attrs;
mod cache;
mod centre;
mod check;
mod chunk;
mod clock;
mod country;
mod elevation;
mod filter;
mod held;
mod land;
mod landcover;
mod map;
mod natural_earth;
mod plain;
mod plan;
mod rejoin;
mod remote;
mod settings;
mod shapefile;
mod shared;
mod source;
mod spill;
mod store;
mod strokes;
mod tuple;
mod wkb;
mod write;
mod zip;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use kiln_core::report::Run;
use kiln_core::{
    BASE_LEVEL, Bbox, Counter, Counts, DatasetId, GeomKind, Resources, Role, WorldXY, unproject,
};
use kiln_settings::{AttrKind, AttributeSpec, IngestSettings, KeyColumns, SettingsError};
use kiln_store::{
    DatasetManifest, Extent, Manifest, ShardEntry, SourceFile, Store, StoreBuilder, StoreError,
};

use crate::cache::Cache;
use crate::clock::{Clock, Stage, StageTimes, dataset_reports};
use crate::country::{Countries, Need};
use crate::land::Land;
use crate::natural_earth::Places;
use crate::plain::write_plain;
use crate::remote::Remote;
use crate::settings::{GAP, SPLIT};
use crate::store::{prefetch_bytes, write_store};

pub use elevation::{ELEVATION_URL, fetch_elevation};
pub use landcover::{LANDCOVER_URL, fetch_landcover};
pub use natural_earth::{NATURAL_EARTH_URL, fetch_natural_earth};
pub use remote::{Release, latest_release};
pub use settings::load_settings;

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
    // Read when the settings hold `natural_earth.polygon` or a `natural_earth` column.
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

// A written shard's counts, entry (None when it holds nothing) and check.
pub(crate) type Shard = (Counts, Option<ShardEntry>, u128);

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
        land: None,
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
    if plan.land {
        let _stage = run.stage("ingest.land");
        ctx.land = Some(Land::load(&ctx, run)?);
    }
    let settings = &opts.settings.datasets;
    if settings.values().any(|ds| !ds.natural_earth.is_empty()) {
        let _stage = run.stage("ingest.natural_earth.places");
        ctx.places = Some(Places::load(&opts.natural_earth)?);
    }
    run.set_release(plan.release.clone());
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
    if let Some(ne) = &plan.natural_earth {
        let _stage = run.stage("ingest.natural_earth");
        let w = natural_earth::write(&ctx, ne, &builder, run)?;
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

pub(crate) struct IngestCtx {
    pub opts: IngestOptions,
    pub remote: Arc<Remote>,
    pub countries: Option<Countries>,
    pub land: Option<Land>,
    pub places: Option<Places>,
}

pub(crate) fn io_error(path: &Path) -> impl FnOnce(std::io::Error) -> IngestError + '_ {
    move |source| IngestError::Io {
        path: path.to_owned(),
        source,
    }
}
