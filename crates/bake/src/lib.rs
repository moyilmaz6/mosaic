mod attrs;
mod chain;
mod clock;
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

use kiln_core::report::{LayerReport, PhaseReport, Run, ZoomReport};
use kiln_core::{Bbox, Counter, Counts, Resources, ZoomRange, project};
use kiln_pmtiles::{ArchiveMeta, PmtilesError, TaskOut, VectorLayer, join};
use kiln_settings::{Profile, SettingsError};
use kiln_store::{Extent, Store, StoreError};
use rayon::prelude::*;

pub use rule::LimitError;

use crate::clock::{FULL_ZOOM, MAX_SHIFT, Phase, Timed};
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
    let mut zoom_counts: BTreeMap<u8, Counts> = BTreeMap::new();
    let mut timed: BTreeMap<(u8, u16), Timed> = BTreeMap::new();
    let mut sizes: BTreeMap<(u16, u8), Vec<u64>> = BTreeMap::new();
    let mut outs: Vec<TaskOut> = Vec::with_capacity(results.len());
    for r in results {
        counts += &r.counts;
        *zoom_counts.entry(r.zoom).or_default() += &r.counts;
        for (layer, t) in (0u16..).zip(&r.timed).filter(|(_, t)| t.units > 0) {
            *timed.entry((r.zoom, layer)).or_default() += t;
        }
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
    run.add_zooms(zoom_reports(&zoom_counts));
    run.add_phases(phase_reports(&rules, &timed));
    run.add_note(format!(
        "bake.ns.*: thread wall time. bake.ns.task covers whole tasks and bake.ns.window their \
         windows, both measured in every task; the unit phases are sampled: every unit at zooms \
         up to {FULL_ZOOM}, above that the units of one tile in 2^(z - {FULL_ZOOM}) (at most 1 in \
         2^{MAX_SHIFT}) picked by a hash of the tile id, scaled by that rate (units.timed counts \
         them). find: window cells, block and piece box tests and interior records in units \
         (finding in all = window + find); polygons: class rules, common-path ring, clip, snap, \
         validity; union: every union, in repair and merge; merge: merge groups without the \
         union; lines: line class rules, strokes, chains, spans, clip, snap; points: point class \
         rules, point tests, label grid; attributes: attribute columns and feature ids; order; \
         encode. The phases partition the units' time; the rest of bake.ns.task is the window and \
         the quiet-node tests of the descent."
    ));

    let meta = archive_meta(&profile, &store, &rules, zooms, opts.bbox, run.build());
    run.add_note(format!(
        "archive bounds {:.6},{:.6},{:.6},{:.6}, centre zoom {}",
        meta.bounds.min_lon,
        meta.bounds.min_lat,
        meta.bounds.max_lon,
        meta.bounds.max_lat,
        meta.center_zoom
    ));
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
    // The area asked for, else the data's box: an extract's stored polygons can reach far outside it.
    let bounds = bbox
        .or(match manifest.extent {
            Extent::Bbox(b) => Some(b),
            Extent::Planet => None,
        })
        .or(manifest.bounds)
        .unwrap_or(Bbox {
            min_lon: -180.0,
            min_lat: -85.051_128_779_806_59,
            max_lon: 180.0,
            max_lat: 85.051_128_779_806_59,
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
        center_zoom: center_zoom(&bounds, zooms),
        extra: match serde_json::to_value(&profile.metadata) {
            Ok(serde_json::Value::Object(map)) => map,
            _ => serde_json::Map::new(),
        },
        engine_build: build,
        store_root: manifest.root,
    }
}

// The deepest zoom at which `b` fits in one tile's width and height, within `zooms`.
fn center_zoom(b: &Bbox, zooms: ZoomRange) -> u8 {
    const WORLD: f64 = 4_294_967_296.0;
    let (top_left, bottom_right) = (project(b.min_lon, b.max_lat), project(b.max_lon, b.min_lat));
    let w = (bottom_right.x as f64 - top_left.x as f64) / WORLD;
    let h = (f64::from(bottom_right.y) - f64::from(top_left.y)) / WORLD;
    // The cast saturates: a point box gives 255, a box wider than the world 0.
    ((-w.max(h).log2()).floor() as u8).clamp(zooms.min, zooms.max)
}

// The counters of each zoom's tasks; every one listed, zeros too, so reports compare by key.
const ZOOM_COUNTERS: [Counter; 31] = [
    Counter::Tasks,
    Counter::TilesOut,
    Counter::TaskBytes,
    Counter::UnitsComputed,
    Counter::UnitsFill,
    Counter::UnitsEmpty,
    Counter::UnitsTimed,
    Counter::FeaturesOut,
    Counter::VerticesOut,
    Counter::WindowShards,
    Counter::BlocksTested,
    Counter::BlocksOpened,
    Counter::PiecesTested,
    Counter::PiecesHit,
    Counter::PathCommon,
    Counter::PathGeneral,
    Counter::PathSlow,
    Counter::PathSkippedBox,
    Counter::UnionCalls,
    Counter::NsTask,
    Counter::NsWindow,
    Counter::NsFind,
    Counter::NsPolygons,
    Counter::NsUnion,
    Counter::NsMerge,
    Counter::NsLines,
    Counter::NsPoints,
    Counter::NsAttributes,
    Counter::NsOrder,
    Counter::NsEncode,
    Counter::FeaturesRepaired,
];

fn zoom_reports(per: &BTreeMap<u8, Counts>) -> Vec<ZoomReport> {
    per.iter()
        .map(|(&zoom, c)| ZoomReport {
            zoom,
            counters: ZOOM_COUNTERS
                .iter()
                .map(|&k| (k.name().to_owned(), c[k]))
                .collect(),
        })
        .collect()
}

// Phase times per (zoom, layer) that timed a unit, every phase listed.
fn phase_reports(rules: &Rules<'_>, timed: &BTreeMap<(u8, u16), Timed>) -> Vec<PhaseReport> {
    timed
        .iter()
        .map(|(&(zoom, layer), t)| PhaseReport {
            zoom,
            layer: rules.layers[usize::from(layer)].name.clone(),
            units_timed: t.units,
            ns: Phase::ALL
                .iter()
                .zip(&t.ns)
                .map(|(p, &n)| (p.name().to_owned(), n))
                .collect(),
        })
        .collect()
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
