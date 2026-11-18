use std::cell::RefCell;
use std::time::Instant;

use kiln_core::{Counter, Counts, GeomKind, Node, WorldRect};
use kiln_pmtiles::TaskOut;

use crate::plan::{Task, contains, overlaps};
use crate::rule::{Rule, Rules};
use crate::unit::{Unit, UnitScratch, grow, unit};
use crate::window::{CellBox, Interiors, Window};
use crate::{line, points};

const WORLD: i64 = 1 << 32;

// One task's tiles and what it measured; nothing depends on when it ran.
pub(crate) struct TaskResult {
    pub zoom: u8,
    pub out: TaskOut,
    pub counts: Counts,
    // (layer, bytes) of every data unit.
    pub sizes: Vec<(u16, u32)>,
}

thread_local! {
    static SCRATCH: RefCell<UnitScratch> = RefCell::default();
}

// The tiles of one task in TileID order: its window resolved once, then a quadtree descent where a
// node with no piece in it and its margin is one run computed from its first tile.
pub(crate) fn run_task(
    rules: &Rules<'_>,
    interiors: &Interiors,
    task: Task,
    bound: Option<WorldRect>,
) -> TaskResult {
    let t0 = Instant::now();
    let zr = rules.at(task.zoom);
    let reach = zr.iter().map(|r| r.buffer + r.margin).max().unwrap_or(0);
    let window = Window::new(zr, reach_of(task.node, reach), interiors);
    let mut res = TaskResult {
        zoom: task.zoom,
        out: TaskOut::default(),
        counts: Counts::default(),
        sizes: Vec::new(),
    };
    res.counts[Counter::Tasks] = 1;
    res.counts[Counter::NsWindow] = t0.elapsed().as_nanos() as u64;
    let t = Walk {
        rules,
        zr,
        zoom: task.zoom,
        bound,
        reach,
        window: &window,
    };
    SCRATCH.with_borrow_mut(|s| t.descend(task.node, s, &mut res));
    res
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
    rules: &'a Rules<'s>,
    zr: &'a [Rule<'s>],
    zoom: u8,
    bound: Option<WorldRect>,
    reach: i64,
    window: &'a Window<'s>,
}

impl Walk<'_, '_> {
    fn descend(&self, node: Node, s: &mut UnitScratch, res: &mut TaskResult) {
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
            self.tile(first, 1 << up, s, res);
            return;
        }
        for child in node.children() {
            self.descend(child, s, res);
        }
    }

    // The tile's non-empty units in layer order; the same for `run` tiles from it.
    fn tile(&self, tile: Node, run: u64, s: &mut UnitScratch, res: &mut TaskResult) {
        let start = res.out.bytes.len();
        let (mut any, mut fill) = (false, true);
        for rule in self.zr {
            let layer = &self.rules.layers[usize::from(rule.layer)];
            let before = res.out.bytes.len();
            let c = &mut res.counts;
            let unit = match rule.kind {
                GeomKind::Point => points::unit,
                GeomKind::Line => line::unit,
                GeomKind::Polygon => unit,
            };
            match unit(rule, layer, tile, self.window, s, c, &mut res.out.bytes) {
                Unit::Empty => c[Counter::UnitsEmpty] += 1,
                Unit::Fill => {
                    c[Counter::UnitsFill] += 1;
                    any = true;
                }
                Unit::Data => {
                    c[Counter::UnitsComputed] += 1;
                    any = true;
                    fill = false;
                    let len = (res.out.bytes.len() - before) as u32;
                    res.sizes.push((rule.layer, len));
                }
            }
        }
        res.out.push(tile.tile_id(), run, start, any && fill);
    }
}
