mod assemble;
mod cache;
mod features;
mod functions;
mod item;
mod merge;
mod order;
mod plan;
mod points;
mod read;
mod rule;
mod run;
mod select;
mod spans;
mod unit;
mod watch;

use std::path::PathBuf;

use kiln_core::{Bbox, Resources, ZoomRange};
use kiln_pmtiles::{Archive, PmtilesError};
use kiln_settings::SettingsError;
use kiln_store::{Batch, Store, StoreError};

pub use cache::unit_key;
pub use item::bake_item;
pub use kiln_core::ItemId;
pub use plan::plan;
pub use read::{clip_rect, read_region};
pub use rule::{LayerZoomRule, LimitError, RuleSet};
pub use run::run;
pub use unit::{Unit, UnitInspect, compute_unit, inspect_unit};

#[derive(Clone, Debug, PartialEq)]
pub struct BakeOptions {
    pub store: PathBuf,
    pub out: PathBuf,
    // None = the embedded default profile.
    pub profile: Option<PathBuf>,
    // None = 0..profile max_zoom.
    pub zooms: Option<ZoomRange>,
    // None = the store's extent.
    pub bbox: Option<Bbox>,
    // Ignore the archive at `out` and its key file as a cache.
    pub cold: bool,
    pub watch: bool,
    // Work dir default: <out>.work.
    pub resources: Resources,
}

// What every item of one bake shares; built by `run`.
#[allow(dead_code)] // skeleton: remove once the items use it
pub struct BakeCtx {
    pub(crate) opts: BakeOptions,
    // Run::build() of the bake.
    pub(crate) build: [u8; 32],
    pub(crate) store: Store,
    pub(crate) rules: RuleSet,
    pub(crate) cache: Option<Archive>,
    // <out>.work/<run-hash>
    pub(crate) work: PathBuf,
}

// One thread's reusable buffers for `compute_unit`.
#[allow(dead_code)] // skeleton: remove once the items use it
#[derive(Default)]
pub struct Scratch {
    pub(crate) batch: Batch,
}

#[derive(Debug, thiserror::Error)]
pub enum BakeError {
    #[error(transparent)]
    Settings(#[from] SettingsError),
    #[error(transparent)]
    Limit(#[from] LimitError),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Archive(#[from] PmtilesError),
    #[error(transparent)]
    Watch(#[from] notify::Error),
    #[error(transparent)]
    ThreadPool(#[from] rayon::ThreadPoolBuildError),
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
}

pub type Result<T, E = BakeError> = std::result::Result<T, E>;
