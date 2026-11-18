use std::ops::Range;

use kiln_core::{BASE_LEVEL, DatasetId, Node, WorldRect};
use kiln_store::{CellView, InteriorRow};

use crate::rule::Rule;

// World units per base cell side, and base cells across the world.
pub(crate) const CELL_SHIFT: u32 = 32 - BASE_LEVEL as u32;
pub(crate) const CELLS: i64 = 1 << BASE_LEVEL;
const WORLD: i64 = 1 << 32;

// Base cells as unwrapped columns x (another world copy outside 0..CELLS) and rows y, inclusive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CellBox {
    pub x0: i64,
    pub y0: u32,
    pub x1: i64,
    pub y1: u32,
}

impl CellBox {
    // The base cells sharing area with `r` (y already clamped to the world).
    pub fn of(r: WorldRect) -> CellBox {
        CellBox {
            x0: r.min_x.div_euclid(1 << CELL_SHIFT),
            y0: (r.min_y >> CELL_SHIFT) as u32,
            x1: (r.max_x - 1).div_euclid(1 << CELL_SHIFT),
            y1: ((r.max_y - 1) >> CELL_SHIFT) as u32,
        }
    }

    // The cells' rectangle in world units.
    pub fn rect(self) -> WorldRect {
        WorldRect {
            min_x: self.x0 << CELL_SHIFT,
            min_y: i64::from(self.y0) << CELL_SHIFT,
            max_x: (self.x1 + 1) << CELL_SHIFT,
            max_y: (i64::from(self.y1) + 1) << CELL_SHIFT,
        }
    }
}

// One base cell of a shard at one world copy.
#[derive(Clone, Copy)]
pub(crate) struct WinCell<'s> {
    pub y: u32,
    // Unwrapped column: copy = x div CELLS.
    pub x: i64,
    pub shard: u16,
    pub view: CellView<'s>,
}

// An interior node of a shard at one world copy.
#[derive(Clone, Copy)]
pub(crate) struct WinInterior {
    pub shard: u16,
    pub node: Node,
    pub copy: i64,
    pub row: InteriorRow,
}

// One task's view of a dataset: every cell of the task's node + margin, sorted by (y, x, shard), and
// every interior node sharing area with it. Units index it; none searches the store.
pub(crate) struct DatasetWindow<'s> {
    pub ds: DatasetId,
    pub cells: Vec<WinCell<'s>>,
    pub interiors: Vec<WinInterior>,
}

pub(crate) struct Window<'s> {
    pub datasets: Vec<DatasetWindow<'s>>,
}

impl<'s> Window<'s> {
    // The cells of `region` for every dataset a rule of `rules` reads.
    pub fn new(rules: &[Rule<'s>], region: WorldRect) -> Window<'s> {
        let mut datasets: Vec<DatasetWindow<'s>> = Vec::new();
        let (mut ranges, mut cell_ranges) = (Vec::new(), Vec::new());
        for rule in rules {
            for src in &rule.sources {
                if datasets.iter().any(|d| d.ds == src.ds) {
                    continue;
                }
                let mut w = DatasetWindow {
                    ds: src.ds,
                    cells: Vec::new(),
                    interiors: Vec::new(),
                };
                for copy in region.min_x.div_euclid(WORLD)..=(region.max_x - 1).div_euclid(WORLD) {
                    let local = WorldRect {
                        min_x: (region.min_x - copy * WORLD).max(0),
                        max_x: (region.max_x - copy * WORLD).min(WORLD),
                        ..region
                    };
                    cell_ranges.clear();
                    hilbert_ranges(Node::root(), &local, BASE_LEVEL, &mut cell_ranges);
                    for (si, shard) in src.shards.iter().enumerate() {
                        for h in &cell_ranges {
                            for view in shard.view.cells(h.clone()) {
                                let n = Node::from_hilbert(BASE_LEVEL, view.hilbert);
                                w.cells.push(WinCell {
                                    y: n.y,
                                    x: i64::from(n.x) + copy * CELLS,
                                    shard: si as u16,
                                    view,
                                });
                            }
                        }
                        if shard.view.entry.interiors == 0 {
                            continue;
                        }
                        for level in 0..=BASE_LEVEL {
                            ranges.clear();
                            hilbert_ranges(Node::root(), &local, level, &mut ranges);
                            let up = 2 * u32::from(BASE_LEVEL - level);
                            for h in &ranges {
                                let (keys, rows) = shard.view.interiors(h.start << up..h.end << up);
                                for (&key, &row) in keys.iter().zip(rows) {
                                    if key & 0xff != u64::from(level) {
                                        continue;
                                    }
                                    w.interiors.push(WinInterior {
                                        shard: si as u16,
                                        node: Node::from_hilbert(level, (key >> 8) >> up),
                                        copy,
                                        row,
                                    });
                                }
                            }
                        }
                    }
                }
                w.cells.sort_unstable_by_key(|c| (c.y, c.x, c.shard));
                datasets.push(w);
            }
        }
        Window { datasets }
    }

    pub fn dataset(&self, ds: DatasetId) -> Option<&DatasetWindow<'s>> {
        self.datasets.iter().find(|d| d.ds == ds)
    }

    // Whether any cell in `b` holds a piece, in any dataset.
    pub fn busy(&self, b: CellBox) -> bool {
        self.datasets.iter().any(|d| {
            (b.y0..=b.y1).any(|y| d.row(y, b.x0, b.x1).any(|(_, c)| !c.view.pieces.is_empty()))
        })
    }
}

impl<'s> DatasetWindow<'s> {
    // The cells of row y from column x0 to x1, inclusive.
    #[inline]
    pub fn row(&self, y: u32, x0: i64, x1: i64) -> impl Iterator<Item = (usize, &WinCell<'s>)> {
        let start = self.cells.partition_point(|c| (c.y, c.x) < (y, x0));
        self.cells[start..]
            .iter()
            .take_while(move |c| c.y == y && c.x <= x1)
            .enumerate()
            .map(move |(i, c)| (start + i, c))
    }
}

// Hilbert ranges at `level` of the nodes sharing area with `r`, ascending and merged.
pub(crate) fn hilbert_ranges(n: Node, r: &WorldRect, level: u8, out: &mut Vec<Range<u64>>) {
    let nr = n.rect();
    if !(nr.min_x < r.max_x && r.min_x < nr.max_x && nr.min_y < r.max_y && r.min_y < nr.max_y) {
        return;
    }
    let within =
        r.min_x <= nr.min_x && nr.max_x <= r.max_x && r.min_y <= nr.min_y && nr.max_y <= r.max_y;
    if n.z < level && !within {
        for child in n.children() {
            hilbert_ranges(child, r, level, out);
        }
        return;
    }
    let shift = 2 * u32::from(level - n.z);
    let h = n.hilbert() << shift..(n.hilbert() + 1) << shift;
    match out.last_mut() {
        Some(last) if last.end == h.start => last.end = h.end,
        _ => out.push(h),
    }
}
