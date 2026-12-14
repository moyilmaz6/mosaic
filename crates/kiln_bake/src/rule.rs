use std::collections::BTreeMap;
use std::sync::Arc;

use kiln_core::{Counter, Counts, DatasetId, GRID_SHIFT, GeomKind, KeepZoom};
use kiln_expr::{Eval, Frame, Program, Saved};
use kiln_store::{Column, ShardView};

use crate::altitude::Altitudes;
use crate::row::StoreRow;
use kiln_profile::{Check, Raised};

pub(crate) const EXTENT: u32 = tessera::GRID as u32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OutType {
    Bool,
    I64,
    F64,
    F32,
    Str,
}

// What a layer shows at every zoom.
#[derive(Clone)]
pub(crate) struct LayerOut {
    pub name: String,
    pub kind: GeomKind,
    pub labels: bool,
    pub raised: Option<Raised>,
    pub min_zoom: u8,
    pub max_zoom: u8,
    // The profile's classes, then in a layer with views each base's disputed class and the view classes.
    pub classes: Vec<String>,
    pub disputed: BTreeMap<String, String>,
    pub views: Option<LayerViews>,
    pub spacing_px: Option<u16>,
}

#[derive(Clone, Default)]
pub(crate) struct LayerViews {
    pub bases: usize,
    // By view code (0 plain, 1 disputed, 2 + i combo i), then base class; None where no range has the pair.
    pub classes: Vec<Option<u8>>,
}

impl LayerViews {
    #[inline]
    pub fn class(&self, base: usize, code: u16) -> Option<u8> {
        self.classes
            .get(usize::from(code) * self.bases + base)
            .copied()
            .flatten()
    }
}

// The effective rule of one (layer, zoom), limits applied.
pub(crate) struct Rule<'s> {
    pub layer: u16,
    pub zoom: u8,
    pub kind: GeomKind,
    pub raised: Option<Raised>,
    // Volume layers: the column of `yields`.
    pub yields: Option<usize>,
    // Volume layers: how near, in tile grid steps, a yielding footprint and its cutters weld before the cut.
    pub weld: i64,
    pub buffer: i64,
    // The read margin beyond the clip square, in world units: the widest of any class.
    pub margin: i64,
    // Polygon features with equal output attributes are unioned.
    pub merge: bool,
    // Every union result is checked with `feature_valid`, and dropped when it fails.
    pub check_union: bool,
    // Polygon layers only; applied before the clip.
    pub smooth: Option<Smooth>,
    pub sources: Vec<Source<'s>>,
    // The layer's program specialized to this zoom and one class key each; shards point into it.
    pub programs: Vec<ClassProgram>,
    pub outputs: Outputs,
    // Per-range outputs read length_m, mercator_scale, id, climate or altitude_m here: rows are (stroke, tuple), not tuples.
    pub stroke_rows: bool,
    pub grid: Option<LabelCells>,
    pub label: Option<LabelRule>,
    // When the bake reads altitude_m: the bake's elevation files of ALTITUDE_ZOOM.
    pub altitudes: Option<Arc<Altitudes>>,
}

// A label layer's columns, as indexes of `Outputs::columns`: the class is column 0, the rank after the attributes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LabelRule {
    pub name: usize,
    // The names in each manifest language follow `name`.
    pub languages: usize,
    pub language: Option<usize>,
    pub code: Option<usize>,
    pub anchors: Option<Anchors>,
}

// An anchor every `every` along units and at each run's middle, its path `reach` grid steps each way.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Anchors {
    pub every: u64,
    pub reach: f64,
    pub path: bool,
}

// Corner rounding in frame grid steps: the radius, and how far a curve may stray from its segments.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Smooth {
    pub radius: f64,
    pub tol: f64,
}

// Output indexes of the layer's program, the same in every specialization.
#[derive(Clone, Debug)]
pub(crate) struct Outputs {
    pub filter: Option<usize>,
    pub min_zoom: Option<usize>,
    pub max_zoom: Option<usize>,
    // The attribute columns in field order, then the rank's.
    pub columns: Vec<(usize, OutType)>,
    pub attrs: usize,
}

pub(crate) struct ClassProgram {
    pub program: Program,
    pub gate: Gate,
    pub cut: Cut,
}

// What the class's geometry is cut to at this zoom.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cut {
    pub part_t: KeepZoom,
    pub vertex_t: KeepZoom,
}

// The gate outputs a row still has to pass, by where they are checked; the others pass for every row of the class.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Gate {
    // Per feature row, or per stroke in a line layer.
    pub row: Checks,
    // Line layers: per range tuple.
    pub range: Checks,
}

// At most one output each for `where`, the feature min zoom and the feature max zoom, in that order.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Checks(pub [Option<(usize, Check)>; 3]);

impl Checks {
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.0.iter().all(Option::is_none)
    }

    pub fn outputs(&self) -> impl Iterator<Item = usize> + '_ {
        self.0.iter().flatten().map(|&(i, _)| i)
    }
}

// The label grid at one zoom: 2^level cells across a tile, at most `limit` points each.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LabelCells {
    pub level: u32,
    pub limit: u32,
}

// One dataset of the layer with a class taken at this zoom.
pub(crate) struct Source<'s> {
    pub ds: DatasetId,
    // Ingest pins the junctions of its shared stretches at KeepZoom::MIN.
    pub pins: bool,
    pub shards: Vec<ShardRule<'s>>,
}

pub(crate) struct ShardRule<'s> {
    pub view: ShardView<'s>,
    // Per shard class code: its program in `Rule::programs`, or NONE when the rule does not take it.
    pub class_program: Vec<u32>,
    // Per store path of the layer: the shard's column, by feature row; in a line layer by tuple row.
    pub columns: Vec<Column<'s>>,
    // A layer with views: each tuple's view code (`LayerViews`), or each feature's in a label layer; empty otherwise.
    pub views: Arc<[u16]>,
    // A label layer from lines: the along of each stroke's range starts and end.
    pub alongs: Arc<crate::paths::Alongs>,
}

pub(crate) const NONE: u32 = u32::MAX;

impl ShardRule<'_> {
    #[inline]
    pub fn program(&self, code: u16) -> Option<u32> {
        self.class_program
            .get(usize::from(code))
            .copied()
            .filter(|&p| p != NONE)
    }
}

// The tolerance of vertex threshold `t` in world units, rounded up to whole grid steps plus one step.
pub(crate) fn margin(finest_tolerance_px: f64, t: KeepZoom) -> i64 {
    let effective = finest_tolerance_px * kiln_math::exp2_sixteenths(384 - i32::from(t.0));
    let step = 1i64 << GRID_SHIFT;
    step * ((effective / step as f64).ceil().min(f64::from(1 << 30)) as i64 + 1)
}

impl Rule<'_> {
    #[inline]
    pub fn pins(&self, si: usize) -> bool {
        self.smooth.is_some() && self.sources[si].pins
    }

    // The cut of the row's class (the first program's for a class the rule does not take).
    #[inline]
    pub fn cut(&self, shard: &ShardRule<'_>, row: u32) -> Cut {
        let p = shard.program(shard.view.feature(row).class).unwrap_or(0);
        self.programs[p as usize].cut
    }

    #[inline]
    pub fn run_cut(&self, shard: &ShardRule<'_>, class: u16) -> Option<Cut> {
        shard.program(class).map(|p| self.programs[p as usize].cut)
    }

    // The class program when the row passes the per-row gate, with the gate's lets id in `saved`, or NONE.
    #[inline]
    pub fn select(
        &self,
        shard: &ShardRule<'_>,
        row: u32,
        frame: &mut Frame,
        saved: Option<&mut Saved>,
        counts: &mut Counts,
    ) -> Option<(u32, u32)> {
        let f = shard.view.feature(row);
        let p = shard.program(f.class)?;
        let cp = &self.programs[p as usize];
        if cp.gate.row.is_empty() {
            return Some((p, NONE));
        }
        let r = StoreRow::new(
            &shard.columns,
            row,
            f.fact,
            f.tiebreak,
            Some(f.id().0),
            self.altitudes.as_deref(),
        );
        let mut e = cp.program.row(&r, frame);
        if !self.passes(&cp.gate.row, &mut e, counts) {
            return None;
        }
        Some((p, saved.map_or(NONE, |s| e.save(s))))
    }

    // A failing row adds one failed evaluation of `where` or of a feature zoom to the tallies.
    #[inline]
    pub fn passes(&self, checks: &Checks, e: &mut Eval<'_>, counts: &mut Counts) -> bool {
        for &(i, check) in checks.0.iter().flatten() {
            if !check.pass(e.eval(i), self.zoom) {
                counts[match check {
                    Check::Filter => Counter::DropWhereEvals,
                    Check::MinZoom | Check::MaxZoom => Counter::DropFeatureZoomEvals,
                }] += 1;
                return false;
            }
        }
        true
    }
}
