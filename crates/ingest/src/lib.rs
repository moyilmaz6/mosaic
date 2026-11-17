// The only crate that reads Parquet; it writes the store only through `StoreWriter`.

mod derive;
mod map;
mod merge;
mod plan;
mod records;
mod remote;
mod runs;
mod shape;
mod shared;
mod source;
mod strokes;

use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;

use kiln_core::report::Run;
use kiln_core::{Bbox, DatasetId, Resources};
use kiln_settings::{IngestSettings, SettingsError};
use kiln_store::StoreError;

pub use records::{Facts, WholeFeature, WholePart, WholeRange};
pub use remote::{Release, latest_release};
pub use source::{WholeFeatures, whole_features};

#[derive(Clone, Debug, PartialEq)]
pub struct IngestOptions {
    pub source: Source,
    pub store: PathBuf,
    // None = the whole source.
    pub bbox: Option<Bbox>,
    // None = the embedded default settings.
    pub settings: Option<PathBuf>,
    // None = from `plan`.
    pub from_pass: Option<Pass>,
    // Work dir default: <store>/.work.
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Pass {
    Plan,
    Map,
    Shared,
    Shape,
    Strokes,
    Merge,
    Derive,
}

impl Pass {
    pub const ALL: [Pass; 7] = [
        Pass::Plan,
        Pass::Map,
        Pass::Shared,
        Pass::Shape,
        Pass::Strokes,
        Pass::Merge,
        Pass::Derive,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Pass::Plan => "plan",
            Pass::Map => "map",
            Pass::Shared => "shared",
            Pass::Shape => "shape",
            Pass::Strokes => "strokes",
            Pass::Merge => "merge",
            Pass::Derive => "derive",
        }
    }

    // The report stage name, "ingest.<pass>".
    pub fn stage(self) -> &'static str {
        match self {
            Pass::Plan => "ingest.plan",
            Pass::Map => "ingest.map",
            Pass::Shared => "ingest.shared",
            Pass::Shape => "ingest.shape",
            Pass::Strokes => "ingest.strokes",
            Pass::Merge => "ingest.merge",
            Pass::Derive => "ingest.derive",
        }
    }
}

impl fmt::Display for Pass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl FromStr for Pass {
    type Err = String;

    fn from_str(s: &str) -> Result<Pass, String> {
        Pass::ALL
            .into_iter()
            .find(|p| p.name() == s)
            .ok_or_else(|| format!("unknown pass {s:?}"))
    }
}

#[derive(Debug, thiserror::Error)]
pub enum IngestError {
    #[error(transparent)]
    Settings(#[from] SettingsError),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Parquet(#[from] parquet::errors::ParquetError),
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

pub fn run(opts: &IngestOptions, run: &mut Run) -> Result<()> {
    let ctx = IngestCtx::new(opts)?;
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(ctx.threads)
        .build()?;
    let first = opts.from_pass.unwrap_or(Pass::Plan);
    for pass in Pass::ALL.into_iter().filter(|p| *p >= first) {
        let _stage = run.stage(pass.stage());
        let step: fn(&IngestCtx, &mut Run) -> Result<()> = match pass {
            Pass::Plan => plan::run,
            Pass::Map => map::run,
            Pass::Shared => shared::run,
            Pass::Shape => shape::run,
            Pass::Strokes => strokes::run,
            Pass::Merge => merge::run,
            Pass::Derive => derive::run,
        };
        pool.install(|| step(&ctx, run))?;
    }
    Ok(())
}

#[allow(dead_code)] // skeleton: remove once the passes use it
pub(crate) struct IngestCtx {
    pub opts: IngestOptions,
    pub settings: IngestSettings,
    pub work_dir: PathBuf,
    pub threads: usize,
    pub memory_mb: u64,
}

#[allow(dead_code)] // skeleton: remove once the passes use it
impl IngestCtx {
    fn new(opts: &IngestOptions) -> Result<IngestCtx> {
        Ok(IngestCtx {
            settings: IngestSettings::load(opts.settings.as_deref())?,
            work_dir: opts
                .resources
                .work_dir
                .clone()
                .unwrap_or_else(|| opts.store.join(".work")),
            threads: opts.resources.threads(),
            memory_mb: opts.resources.memory_mb(),
            opts: opts.clone(),
        })
    }

    pub fn work_file(&self, file: WorkFile) -> PathBuf {
        self.work_dir.join(file.name())
    }

    // The dataset's u8 code, as in SegmentRec, PieceRec and the manifest.
    pub fn dataset_code(&self, ds: DatasetId) -> u8 {
        self.settings
            .dataset_code(ds)
            .expect("dataset is enabled in the ingest settings")
    }
}

#[allow(dead_code)]
// skeleton: remove once the passes use it
// Files under the work dir; each pass writes its own and reads earlier passes' files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WorkFile {
    // plan: the IngestPlan.
    Plan,
    // map: LineRec, sorted by (ds, join cell, id).
    Lines,
    // map: SegmentRec, sorted by (ds, a, b).
    Segments,
    // map: the WholeFeature run of one shared dataset, in row order.
    Whole(DatasetId),
    // shared: JunctionMark, sorted by (ds, feature, part, index).
    Junctions,
    // map, shape, strokes: sorted FeatureRec, PieceRec and InteriorRec runs, merged by `merge`.
    Features(Pass),
    Pieces(Pass),
    Interiors(Pass),
}

#[allow(dead_code)] // skeleton: remove once the passes use it
impl WorkFile {
    fn name(self) -> String {
        match self {
            WorkFile::Plan => "plan".to_owned(),
            WorkFile::Lines => "lines.run".to_owned(),
            WorkFile::Segments => "segments.run".to_owned(),
            WorkFile::Whole(ds) => format!("whole.{ds}.run"),
            WorkFile::Junctions => "junctions.run".to_owned(),
            WorkFile::Features(p) => format!("features.{p}.run"),
            WorkFile::Pieces(p) => format!("pieces.{p}.run"),
            WorkFile::Interiors(p) => format!("interiors.{p}.run"),
        }
    }
}
