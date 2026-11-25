mod attrs;
mod bind;
mod chain;
mod clock;
mod explain;
mod join;
mod line;
mod order;
mod plan;
mod points;
mod row;
mod rule;
mod task;
mod unit;
mod window;

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use kiln_core::report::{DropReport, LayerReport, PhaseReport, Run, ZoomReport};
use kiln_core::{Bbox, Budget, Counter, Counts, Resources, ZoomRange, project};
use kiln_expr::Registry;
use kiln_pmtiles::{ArchiveMeta, ArchiveWriter, PmtilesError, VectorLayer};
use kiln_profile::Profile;
use kiln_store::{Extent, Store, StoreError};

pub use bind::{BindError, BoundProfile, bind, explain};

use crate::clock::{FULL_ZOOM, MAX_SHIFT, Phase, Timed};
use crate::plan::{bake_bound, plan, run_order, zoom_range};
use crate::task::{Drops, SizeStats, TaskResult, run_task};
use crate::window::Interiors;

#[derive(Clone, Debug, PartialEq)]
pub struct BakeOptions {
    pub store: PathBuf,
    pub out: PathBuf,
    // None = 0..profile max_zoom.
    pub zooms: Option<ZoomRange>,
    // None = the store's extent.
    pub bbox: Option<Bbox>,
    pub resources: Resources,
    // Every union result is checked for validity.
    pub check_union: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum BakeError {
    #[error(transparent)]
    Bind(#[from] BindError),
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error(transparent)]
    Archive(#[from] PmtilesError),
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
}

pub type Result<T, E = BakeError> = std::result::Result<T, E>;

// Bind, plan, then every task in parallel under the memory budget, each writing its tiles when done; every bake is full.
pub fn bake(
    opts: &BakeOptions,
    profile: &Profile,
    registry: &Registry,
    run: &mut Run,
) -> Result<()> {
    let stage = run.stage("bake.rules");
    let store = Store::open(&opts.store)?;
    let mut rules = bind(profile, &store, registry)?;
    rules.check_union(opts.check_union);
    drop(stage);
    let zooms = zoom_range(opts, &rules);
    let bound = bake_bound(opts, &store);
    let (tasks, interiors) = {
        let _stage = run.stage("bake.plan");
        rayon::join(|| plan(&rules, zooms, bound), || Interiors::new(&rules))
    };
    if let Some(dir) = opts.out.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(dir).map_err(|source| BakeError::Io {
            path: dir.to_path_buf(),
            source,
        })?;
    }
    let writer = ArchiveWriter::create(&opts.out)?;
    let memory = (opts.resources.memory_mb() << 20)
        .saturating_sub(interiors.bytes())
        .saturating_sub(writer.resident())
        .max(1);
    let budget = Budget::new(memory);
    let alone = tasks.iter().filter(|t| t.bytes >= memory).count();
    let totals = Mutex::new(Totals {
        drops: vec![Drops::default(); rules.layers.len()],
        ..Totals::default()
    });
    {
        let _stage = run.stage("bake.tasks");
        budget.each(
            &run_order(&tasks),
            |t| t.bytes,
            |&t| {
                let r = run_task(&rules, &interiors, t, bound, &writer)?;
                totals
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .add(&r);
                Ok::<_, PmtilesError>(())
            },
        )?;
    }
    let Totals {
        counts,
        zoom_counts,
        timed,
        sizes,
        drops,
    } = totals.into_inner().unwrap_or_else(PoisonError::into_inner);
    run.add_counts(&counts);
    run.add_layers(layer_reports(&rules, sizes));
    run.add_drops(drop_reports(&rules, &drops));
    run.add_zooms(zoom_reports(&zoom_counts));
    run.add_phases(phase_reports(&rules, &timed));
    if alone > 0 {
        run.add_note(format!(
            "{alone} tasks estimated above the memory budget ran alone"
        ));
    }
    run.add_note(format!(
        "bake.ns.*: thread wall time. bake.ns.task covers whole tasks and bake.ns.window their \
         windows, both measured in every task; the unit phases are sampled: every unit at zooms \
         up to {FULL_ZOOM}, above that the units of one tile in 2^(z - {FULL_ZOOM}) (at most 1 in \
         2^{MAX_SHIFT}) picked by a hash of the tile id, scaled by that rate (units.timed counts \
         them). find: window cells, block and piece box tests and interior records in units \
         (finding in all = window + find); polygons: class rules, common-path ring, clip, snap, \
         validity; union: clustering and every union, in repair and merge; merge: merge groups \
         without the union; lines: line class rules, strokes, chains, spans, clip, snap; points: \
         point class rules, point tests, label grid; attributes: attribute columns and feature \
         ids; order; encode. The phases partition the units' time; the rest of bake.ns.task is the window and \
         the quiet-node tests of the descent."
    ));

    let meta = archive_meta(profile, &store, &rules, zooms, opts.bbox, run.build());
    writer.finish(&meta, run)?;
    Ok(())
}

// Every task's measurements, summed as tasks finish; sums only, so the order they finish in is invisible.
#[derive(Default)]
struct Totals {
    counts: Counts,
    zoom_counts: BTreeMap<u8, Counts>,
    timed: BTreeMap<(u8, u16), Timed>,
    sizes: BTreeMap<(u16, u8), SizeStats>,
    drops: Vec<Drops>,
}

impl Totals {
    fn add(&mut self, r: &TaskResult) {
        self.counts += &r.counts;
        *self.zoom_counts.entry(r.zoom).or_default() += &r.counts;
        for (layer, t) in (0u16..).zip(&r.timed).filter(|(_, t)| t.units > 0) {
            *self.timed.entry((r.zoom, layer)).or_default() += t;
        }
        for (total, d) in self.drops.iter_mut().zip(&r.drops) {
            total.merge(*d);
        }
        for (layer, stats) in (0u16..).zip(&r.sizes).filter(|(_, s)| s.units > 0) {
            self.sizes.entry((layer, r.zoom)).or_default().merge(stats);
        }
    }
}

fn archive_meta(
    profile: &Profile,
    store: &Store,
    rules: &BoundProfile<'_>,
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
        center_zoom: center_zoom(&bounds),
        extra: match serde_json::to_value(&profile.metadata) {
            Ok(serde_json::Value::Object(map)) => map,
            _ => serde_json::Map::new(),
        },
        engine_build: build,
        store_root: manifest.root,
    }
}

// The deepest zoom at which `b` fits in one tile's width and height.
fn center_zoom(b: &Bbox) -> u8 {
    const WORLD: f64 = 4_294_967_296.0;
    let (top_left, bottom_right) = (project(b.min_lon, b.max_lat), project(b.max_lon, b.min_lat));
    let w = (bottom_right.x as f64 - top_left.x as f64) / WORLD;
    let h = (f64::from(bottom_right.y) - f64::from(top_left.y)) / WORLD;
    // The cast saturates: a point box gives 255, a box wider than the world 0.
    (-kiln_math::log2(w.max(h))).floor() as u8
}

// The counters of each zoom's tasks; every one listed, zeros too, so reports compare by key.
const ZOOM_COUNTERS: [Counter; 33] = [
    Counter::Tasks,
    Counter::TilesOut,
    Counter::TaskBytes,
    Counter::TaskPieces,
    Counter::TaskEstimate,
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
    Counter::PathSkippedFeatures,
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
fn phase_reports(rules: &BoundProfile<'_>, timed: &BTreeMap<(u8, u16), Timed>) -> Vec<PhaseReport> {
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
fn layer_reports(
    rules: &BoundProfile<'_>,
    sizes: BTreeMap<(u16, u8), SizeStats>,
) -> Vec<LayerReport> {
    sizes
        .into_iter()
        .map(|((layer, zoom), s)| LayerReport {
            layer: rules.layers[usize::from(layer)].name.clone(),
            zoom,
            units: s.units,
            bytes_total: s.total,
            bytes_max: s.max,
            bytes_p99: s.p99(),
        })
        .collect()
}

fn drop_reports(rules: &BoundProfile<'_>, drops: &[Drops]) -> Vec<DropReport> {
    rules
        .layers
        .iter()
        .zip(drops)
        .map(|(l, d)| DropReport {
            layer: l.name.clone(),
            class_runs: d.class_runs,
            where_evals: d.where_evals,
            feature_zoom_evals: d.feature_zoom_evals,
            label_grid_points: d.label_grid_points,
        })
        .collect()
}
