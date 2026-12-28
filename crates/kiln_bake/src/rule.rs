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

#[derive(Clone)]
pub(crate) struct LayerOut {
    pub name: String,
    pub kind: GeomKind,
    pub labels: bool,
    pub raised: Option<Raised>,
    pub min_zoom: u8,
    pub max_zoom: u8,
    pub classes: Vec<String>,
    pub disputed: BTreeMap<String, String>,
    pub views: Option<LayerViews>,
    pub spacing_px: Option<u16>,
}

#[derive(Clone, Default)]
pub(crate) struct LayerViews {
    pub bases: usize,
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

pub(crate) struct Rule<'s> {
    pub layer: u16,
    pub zoom: u8,
    pub kind: GeomKind,
    pub raised: Option<Raised>,
    pub yields: Option<usize>,
    pub weld: i64,
    pub buffer: i64,
    pub margin: i64,
    pub merge: bool,
    pub check_union: bool,
    pub smooth: Option<Smooth>,
    pub sources: Vec<Source<'s>>,
    pub programs: Vec<ClassProgram>,
    pub outputs: Outputs,
    pub stroke_rows: bool,
    pub grid: Option<LabelCells>,
    pub label: Option<LabelRule>,
    pub altitudes: Option<Arc<Altitudes>>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct LabelRule {
    pub name: usize,
    pub languages: usize,
    pub language: Option<usize>,
    pub code: Option<usize>,
    pub anchors: Option<Anchors>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Anchors {
    pub every: u64,
    pub reach: f64,
    pub path: bool,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Smooth {
    pub radius: f64,
    pub tol: f64,
}

#[derive(Clone, Debug)]
pub(crate) struct Outputs {
    pub filter: Option<usize>,
    pub min_zoom: Option<usize>,
    pub max_zoom: Option<usize>,
    pub columns: Vec<(usize, OutType)>,
    pub attrs: usize,
}

pub(crate) struct ClassProgram {
    pub program: Program,
    pub gate: Gate,
    pub cut: Cut,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Cut {
    pub part_t: KeepZoom,
    pub vertex_t: KeepZoom,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Gate {
    pub row: Checks,
    pub range: Checks,
}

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

#[derive(Clone, Copy, Debug)]
pub(crate) struct LabelCells {
    pub level: u32,
    pub limit: u32,
}

pub(crate) struct Source<'s> {
    pub ds: DatasetId,
    pub pins: bool,
    pub shards: Vec<ShardRule<'s>>,
}

pub(crate) struct ShardRule<'s> {
    pub view: ShardView<'s>,
    pub class_program: Vec<u32>,
    pub columns: Vec<Column<'s>>,
    pub views: Arc<[u16]>,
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

    #[inline]
    pub fn cut(&self, shard: &ShardRule<'_>, row: u32) -> Cut {
        let p = shard.program(shard.view.feature(row).class).unwrap_or(0);
        self.programs[p as usize].cut
    }

    #[inline]
    pub fn run_cut(&self, shard: &ShardRule<'_>, class: u16) -> Option<Cut> {
        shard.program(class).map(|p| self.programs[p as usize].cut)
    }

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
