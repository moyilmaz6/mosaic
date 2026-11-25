use std::cell::RefCell;
use std::time::Instant;

use kiln_core::{Counter, Counts, GeomKind, Node, WorldRect};
use kiln_pmtiles::{ArchiveWriter, PmtilesError, TaskOut};

use crate::bind::BoundProfile;
use crate::clock::{Phase, Timed, sample_shift, sampled};
use crate::plan::{Task, contains, overlaps};
use crate::rule::Rule;
use crate::unit::{Unit, UnitScratch, grow, unit};
use crate::window::{CellBox, Interiors, Window};
use crate::{line, points};

const WORLD: i64 = 1 << 32;

// What one task measured; nothing depends on when it ran.
pub(crate) struct TaskResult {
    pub zoom: u8,
    pub counts: Counts,
    // Data unit sizes, per layer.
    pub sizes: Vec<SizeStats>,
    // Per layer.
    pub timed: Vec<Timed>,
    pub drops: Vec<Drops>,
}

// What a layer's rules dropped, summed over units; read off the counters around each unit.
#[derive(Clone, Copy, Default)]
pub(crate) struct Drops {
    pub class_runs: u64,
    pub where_evals: u64,
    pub feature_zoom_evals: u64,
    pub label_grid_points: u64,
}

impl Drops {
    fn of(c: &Counts) -> Drops {
        Drops {
            class_runs: c[Counter::DropClassRuns],
            where_evals: c[Counter::DropWhereEvals],
            feature_zoom_evals: c[Counter::DropFeatureZoomEvals],
            label_grid_points: c[Counter::PointsDroppedGrid],
        }
    }

    fn add_since(&mut self, then: Drops, c: &Counts) {
        let now = Drops::of(c);
        self.class_runs += now.class_runs - then.class_runs;
        self.where_evals += now.where_evals - then.where_evals;
        self.feature_zoom_evals += now.feature_zoom_evals - then.feature_zoom_evals;
        self.label_grid_points += now.label_grid_points - then.label_grid_points;
    }

    pub fn merge(&mut self, o: Drops) {
        self.class_runs += o.class_runs;
        self.where_evals += o.where_evals;
        self.feature_zoom_evals += o.feature_zoom_evals;
        self.label_grid_points += o.label_grid_points;
    }
}

// Fixed-size summary of data unit sizes: count, total, max and a log2 histogram.
#[derive(Clone)]
pub(crate) struct SizeStats {
    pub units: u64,
    pub total: u64,
    pub max: u64,
    buckets: [u64; 64],
}

impl Default for SizeStats {
    fn default() -> Self {
        SizeStats {
            units: 0,
            total: 0,
            max: 0,
            buckets: [0; 64],
        }
    }
}

impl SizeStats {
    pub fn add(&mut self, len: u64) {
        self.units += 1;
        self.total += len;
        self.max = self.max.max(len);
        self.buckets[len.checked_ilog2().unwrap_or(0) as usize] += 1;
    }

    pub fn merge(&mut self, o: &SizeStats) {
        self.units += o.units;
        self.total += o.total;
        self.max = self.max.max(o.max);
        for (a, b) in self.buckets.iter_mut().zip(&o.buckets) {
            *a += b;
        }
    }

    // Upper bound of the bucket holding the 99th percentile rank, at most the max.
    pub fn p99(&self) -> u64 {
        let rank = (self.units * 99).div_ceil(100);
        let mut seen = 0;
        for (i, &n) in self.buckets.iter().enumerate() {
            seen += n;
            if seen >= rank {
                let upper = if i >= 63 { u64::MAX } else { (2u64 << i) - 1 };
                return upper.min(self.max);
            }
        }
        self.max
    }
}

thread_local! {
    static SCRATCH: RefCell<UnitScratch> = RefCell::default();
}

// A task estimated above this leaves its lane's scratch empty, so no lane keeps a large task's capacity.
const SCRATCH_KEEP: u64 = 64 << 20;

// The tiles of one task in TileID order: its window resolved once, then a quadtree descent where a
// node with no piece in it and its margin is one run computed from its first tile.
pub(crate) fn run_task(
    rules: &BoundProfile<'_>,
    interiors: &Interiors,
    task: Task,
    bound: Option<WorldRect>,
    writer: &ArchiveWriter,
) -> Result<TaskResult, PmtilesError> {
    let t0 = Instant::now();
    let zr = rules.at(task.zoom);
    let reach = zr.iter().map(|r| r.buffer + r.margin).max().unwrap_or(0);
    let window = Window::new(zr, reach_of(task.node, reach), interiors);
    let mut res = TaskResult {
        zoom: task.zoom,
        counts: Counts::default(),
        sizes: vec![SizeStats::default(); rules.layers.len()],
        timed: vec![Timed::default(); rules.layers.len()],
        drops: vec![Drops::default(); rules.layers.len()],
    };
    res.counts[Counter::Tasks] = 1;
    res.counts[Counter::TaskPieces] = task.pieces;
    res.counts[Counter::TaskEstimate] = task.bytes;
    res.counts[Counter::WindowShards] = window.shards;
    res.counts[Counter::NsWindow] = t0.elapsed().as_nanos() as u64;
    let t = Walk {
        rules,
        zr,
        zoom: task.zoom,
        bound,
        reach,
        window: &window,
    };
    let mut out = TaskOut::default();
    SCRATCH.with_borrow_mut(|s| {
        t.descend(task.node, s, &mut out, &mut res);
        if task.bytes > SCRATCH_KEEP {
            *s = UnitScratch::default();
        }
    });
    res.counts[Counter::TaskBytes] = out.bytes.len() as u64;
    writer.append(task.index, out)?;
    res.counts[Counter::NsTask] = t0.elapsed().as_nanos() as u64;
    Ok(res)
}

fn reach_of(node: Node, reach: i64) -> WorldRect {
    let r = grow(node.rect(), reach);
    WorldRect {
        min_y: r.min_y.max(0),
        max_y: r.max_y.min(WORLD),
        ..r
    }
}

struct Walk<'a, 's> {
    rules: &'a BoundProfile<'s>,
    zr: &'a [Rule<'s>],
    zoom: u8,
    bound: Option<WorldRect>,
    reach: i64,
    window: &'a Window<'s>,
}

impl Walk<'_, '_> {
    fn descend(&self, node: Node, s: &mut UnitScratch, out: &mut TaskOut, res: &mut TaskResult) {
        let whole = match self.bound {
            None => true,
            Some(b) => {
                if !overlaps(node.rect(), b) {
                    return;
                }
                contains(b, node.rect())
            }
        };
        let quiet = || !self.window.busy(CellBox::of(reach_of(node, self.reach)));
        if node.z == self.zoom || (whole && quiet()) {
            let up = 2 * u32::from(self.zoom - node.z);
            let first = Node::from_hilbert(self.zoom, node.hilbert() << up);
            self.tile(first, 1 << up, s, out, res);
            return;
        }
        for child in node.children() {
            self.descend(child, s, out, res);
        }
    }

    // The tile's non-empty units in layer order; the same for `run` tiles from it.
    fn tile(
        &self,
        tile: Node,
        run: u64,
        s: &mut UnitScratch,
        out: &mut TaskOut,
        res: &mut TaskResult,
    ) {
        let start = out.bytes.len();
        let (mut any, mut fill) = (false, true);
        let shift = sample_shift(self.zoom);
        let timed = sampled(tile, shift);
        for rule in self.zr {
            let layer = &self.rules.layers[usize::from(rule.layer)];
            let before = out.bytes.len();
            let c = &mut res.counts;
            let unit = match rule.kind {
                GeomKind::Point => points::unit,
                GeomKind::Line => line::unit,
                GeomKind::Polygon => unit,
            };
            let then = Drops::of(c);
            s.clock.begin(timed);
            let done = unit(rule, layer, tile, self.window, s, c, &mut out.bytes);
            let ns = s.clock.end();
            res.drops[usize::from(rule.layer)].add_since(then, c);
            if timed {
                let t = &mut res.timed[usize::from(rule.layer)];
                t.units += 1;
                c[Counter::UnitsTimed] += 1;
                for (p, (acc, n)) in Phase::ALL.into_iter().zip(t.ns.iter_mut().zip(ns)) {
                    *acc += n << shift;
                    c[p.counter()] += n << shift;
                }
            }
            match done {
                Unit::Empty => c[Counter::UnitsEmpty] += 1,
                Unit::Fill => {
                    c[Counter::UnitsFill] += 1;
                    any = true;
                }
                Unit::Data => {
                    c[Counter::UnitsComputed] += 1;
                    any = true;
                    fill = false;
                    let len = (out.bytes.len() - before) as u32;
                    res.sizes[usize::from(rule.layer)].add(u64::from(len));
                }
            }
        }
        if out.bytes.len() > start {
            res.counts[Counter::TilesOut] += run;
        }
        out.push(tile.tile_id(), run, start, any && fill);
    }
}
