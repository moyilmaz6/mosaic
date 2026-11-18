// The only crate that reads Parquet.

mod attrs;
#[expect(
    dead_code,
    reason = "chunk fields are read by the chunk writer, the next step"
)]
mod chunk;
mod map;
mod plan;
mod remote;
mod source;
mod wkb;

use std::path::{Path, PathBuf};
use std::str::FromStr;

use kiln_core::report::Run;
use kiln_core::{Bbox, Counts, Resources};
use kiln_settings::{IngestSettings, SettingsError};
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

// Plan, then map; each file's chunks are counted into the report and dropped.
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
        let _stage = run.stage("ingest.map");
        let tallies = plan
            .files
            .par_iter()
            .map(|file| {
                let mut counts = Counts::default();
                for chunk in map::map_file(&ctx, file)? {
                    counts += &chunk.counts;
                }
                Ok(counts)
            })
            .collect::<Result<Vec<Counts>>>()?;
        let mut total = Counts::default();
        tallies.iter().for_each(|c| total += c);
        run.add_counts(&total);
        Ok(())
    })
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
