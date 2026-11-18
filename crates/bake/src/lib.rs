mod attrs;
mod chain;
mod functions;
mod line;
mod order;
mod plan;
mod points;
mod rule;
mod task;
mod unit;
mod window;

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use kiln_core::report::{LayerReport, Run};
use kiln_core::{Bbox, Counts, Resources, ZoomRange};
use kiln_pmtiles::{ArchiveMeta, PmtilesError, TaskOut, VectorLayer, join};
use kiln_settings::{Profile, SettingsError};
use kiln_store::{Extent, Store, StoreError};
use rayon::prelude::*;

pub use rule::LimitError;

use crate::plan::{bake_bound, plan, zoom_range};
use crate::rule::Rules;
use crate::task::{TaskResult, run_task};
use crate::window::Interiors;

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
    pub resources: Resources,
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
    ThreadPool(#[from] rayon::ThreadPoolBuildError),
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
}

pub type Result<T, E = BakeError> = std::result::Result<T, E>;

// Rules, plan, every task in parallel with its tiles in memory, then the join; every bake is full.
pub fn bake(opts: &BakeOptions, run: &mut Run) -> Result<()> {
    let stage = run.stage("bake.rules");
    let profile = Profile::load(opts.profile.as_deref())?;
    let store = Store::open(&opts.store)?;
    let rules = Rules::build(&profile, &store)?;
    drop(stage);
    let zooms = zoom_range(opts, &rules);
    let bound = bake_bound(opts, &store);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(opts.resources.threads())
        .build()?;
    let (tasks, interiors) = {
        let _stage = run.stage("bake.plan");
        pool.install(|| rayon::join(|| plan(&rules, zooms, bound), || Interiors::new(&rules)))
    };
    let results: Vec<TaskResult> = {
        let _stage = run.stage("bake.tasks");
        pool.install(|| {
            tasks
                .par_iter()
                .map(|&t| run_task(&rules, &interiors, t, bound))
                .collect()
        })
    };
    let mut counts = Counts::default();
    let mut sizes: BTreeMap<(u16, u8), Vec<u64>> = BTreeMap::new();
    let mut outs: Vec<TaskOut> = Vec::with_capacity(results.len());
    for r in results {
        counts += &r.counts;
        for &(layer, len) in &r.sizes {
            sizes
                .entry((layer, r.zoom))
                .or_default()
                .push(u64::from(len));
        }
        outs.push(r.out);
    }
    run.add_counts(&counts);
    run.add_layers(layer_reports(&rules, sizes));

    let meta = archive_meta(&profile, &store, &rules, zooms, opts.bbox, run.build());
    if let Some(dir) = opts.out.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(dir).map_err(|source| BakeError::Io {
            path: dir.to_path_buf(),
            source,
        })?;
    }
    pool.install(|| join(&outs, &meta, &opts.out, run))?;
    Ok(())
}

fn archive_meta(
    profile: &Profile,
    store: &Store,
    rules: &Rules<'_>,
    zooms: ZoomRange,
    bbox: Option<Bbox>,
    build: [u8; 32],
) -> ArchiveMeta {
    let manifest = store.manifest();
    let bounds = bbox.unwrap_or(match manifest.extent {
        Extent::Bbox(b) => b,
        Extent::Planet => Bbox {
            min_lon: -180.0,
            min_lat: -85.051_128_779_806_59,
            max_lon: 180.0,
            max_lat: 85.051_128_779_806_59,
        },
    });
    ArchiveMeta {
        name: profile.name.clone(),
        attribution: profile.attribution.clone(),
        layers: rules
            .layers
            .iter()
            .map(|l| VectorLayer {
                id: l.name.clone(),
                min_zoom: l.min_zoom,
                max_zoom: l.max_zoom,
                fields: l
                    .fields
                    .iter()
                    .map(|(name, ty)| (name.clone(), ty.field_type().to_owned()))
                    .collect(),
            })
            .collect(),
        min_zoom: zooms.min,
        max_zoom: zooms.max,
        bounds,
        extra: match serde_json::to_value(&profile.metadata) {
            Ok(serde_json::Value::Object(map)) => map,
            _ => serde_json::Map::new(),
        },
        engine_build: build,
        store_root: manifest.root,
    }
}

// Data unit sizes per (layer, zoom).
fn layer_reports(rules: &Rules<'_>, sizes: BTreeMap<(u16, u8), Vec<u64>>) -> Vec<LayerReport> {
    sizes
        .into_iter()
        .map(|((layer, zoom), mut sizes)| {
            sizes.sort_unstable();
            LayerReport {
                layer: rules.layers[usize::from(layer)].name.clone(),
                zoom,
                units: sizes.len() as u64,
                bytes_total: sizes.iter().sum(),
                bytes_max: sizes[sizes.len() - 1],
                bytes_p99: sizes[(sizes.len() * 99).div_ceil(100) - 1],
            }
        })
        .collect()
}
