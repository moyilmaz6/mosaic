use kiln_core::{DatasetId, GRID_SHIFT, GeomKind, KeepZoom};
use kiln_expr::{Eval, Frame, Level, Program, Value};
use kiln_mlt::OutType;
use kiln_store::{Column, ShardView};

use crate::row::{ROW_LEVEL, StoreRow};

// What a layer shows at every zoom.
pub(crate) struct LayerOut {
    pub name: String,
    pub min_zoom: u8,
    pub max_zoom: u8,
    // The output attributes in profile order.
    pub fields: Vec<(String, OutType)>,
}

// The effective rule of one (layer, zoom), limits applied.
pub(crate) struct Rule<'s> {
    pub layer: u16,
    pub zoom: u8,
    pub kind: GeomKind,
    pub extent: u32,
    // Clip buffer in world units.
    pub buffer: i64,
    // The read margin beyond the clip square, in world units.
    pub margin: i64,
    pub part_t: KeepZoom,
    pub vertex_t: KeepZoom,
    // Polygon features with equal output attributes are unioned.
    pub merge: bool,
    // Each tile feature carries `attrs::feature_id` of its GERS id; never on merge or line layers.
    pub ids: bool,
    pub sources: Vec<Source<'s>>,
    // The layer's program specialized to this zoom and one class key each; shards point into it.
    pub programs: Vec<ClassProgram>,
    pub outputs: Outputs,
    pub sort: Option<SortKey>,
    // Line layers whose expressions read length_m: their rows are (stroke, tuple), not tuples.
    pub stroke_rows: bool,
    pub grid: Option<LabelCells>,
}

// Output indexes of the layer's program, the same in every specialization.
#[derive(Clone, Debug)]
pub(crate) struct Outputs {
    pub filter: Option<usize>,
    pub min_zoom: Option<usize>,
    pub max_zoom: Option<usize>,
    // The attribute columns in field order, then the sort key's.
    pub columns: Vec<(usize, OutType)>,
    pub attrs: usize,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct SortKey {
    pub ty: OutType,
    pub descending: bool,
}

pub(crate) struct ClassProgram {
    pub program: Program,
    pub gate: Gate,
}

// The gate outputs a row still has to pass: the others pass for every row of the class.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Gate {
    pub filter: bool,
    pub min_zoom: bool,
    pub max_zoom: bool,
    pub level: Level,
}

impl Gate {
    // Checked per feature row, or per stroke in a line layer.
    #[inline]
    pub fn per_row(&self) -> bool {
        self.checks() && self.level <= ROW_LEVEL
    }

    // Line layers: checked per range tuple.
    #[inline]
    pub fn per_range(&self) -> bool {
        self.checks() && self.level > ROW_LEVEL
    }

    fn checks(&self) -> bool {
        self.filter || self.min_zoom || self.max_zoom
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
    pub shards: Vec<ShardRule<'s>>,
}

pub(crate) struct ShardRule<'s> {
    pub view: ShardView<'s>,
    // Per shard class code: its program in `Rule::programs`, or NONE when the rule does not take it.
    pub class_program: Vec<u32>,
    // Per store path of the layer: the shard's column, by feature row; in a line layer by tuple row.
    pub columns: Vec<Column<'s>>,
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

    #[inline]
    pub fn takes(&self, code: u16) -> bool {
        self.program(code).is_some()
    }
}

// The effective tolerance of vertex threshold `t` (a little above the asked one from the 1/16
// rounding), rounded up to whole grid steps, plus one step; in world units.
pub(crate) fn margin(finest_tolerance_px: f64, t: KeepZoom) -> i64 {
    let effective = finest_tolerance_px * 2f64.powf(24.0 - f64::from(t.0) / 16.0);
    let step = 1i64 << GRID_SHIFT;
    step * ((effective / step as f64).ceil().min(f64::from(1 << 30)) as i64 + 1)
}

impl Rule<'_> {
    // The row's class program when it passes the per-row gate; a per-range gate waits for the ranges.
    #[inline]
    pub fn select(&self, shard: &ShardRule<'_>, row: u32, frame: &mut Frame) -> Option<u32> {
        let f = shard.view.feature(row);
        let p = shard.program(f.class)?;
        let cp = &self.programs[p as usize];
        if cp.gate.per_row() {
            let r = StoreRow {
                columns: &shard.columns,
                row,
                fact: f.fact,
            };
            if !self.passes(cp, &mut cp.program.row(&r, frame)) {
                return None;
            }
        }
        Some(p)
    }

    #[inline]
    pub fn passes(&self, cp: &ClassProgram, e: &mut Eval<'_>) -> bool {
        let (o, g, z) = (&self.outputs, &cp.gate, self.zoom);
        let mut check = |on: bool, out: Option<usize>, c: Check| {
            !on || out.is_some_and(|i| c.pass(e.eval(i), z))
        };
        check(g.filter, o.filter, Check::Filter)
            && check(g.min_zoom, o.min_zoom, Check::MinZoom)
            && check(g.max_zoom, o.max_zoom, Check::MaxZoom)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Filter,
    MinZoom,
    MaxZoom,
}

impl Check {
    // Only true passes `where`; a null feature zoom hides the row.
    #[inline]
    pub fn pass(self, v: Value<'_>, z: u8) -> bool {
        let z = i64::from(z);
        match self {
            Check::Filter => v == Value::Bool(true),
            Check::MinZoom => matches!(v, Value::Int(m) if m <= z),
            Check::MaxZoom => matches!(v, Value::Int(m) if m >= z),
        }
    }
}
