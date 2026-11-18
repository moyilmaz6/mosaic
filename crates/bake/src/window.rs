use std::ops::Range;

use kiln_core::{BASE_LEVEL, DatasetId, Node, WorldRect};
use kiln_store::{CellView, InteriorRow, ShardView};
use rayon::prelude::*;

use crate::rule::{Rule, Rules, Source};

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

// Every shard's interior records by level, then Hilbert index at that level; built once per bake.
pub(crate) struct Interiors {
    datasets: Vec<(DatasetId, Vec<LevelIndex>)>,
}

struct LevelIndex {
    hilbert: Vec<u32>,
    rows: Vec<InteriorRow>,
    // Level l is `starts[l]..starts[l + 1]`.
    starts: [usize; BASE_LEVEL as usize + 2],
}

impl Interiors {
    pub fn new(rules: &Rules<'_>) -> Interiors {
        let mut sources: Vec<&Source<'_>> = Vec::new();
        for src in rules.zooms.iter().flatten().flat_map(|r| &r.sources) {
            if sources.iter().all(|s| s.ds != src.ds) {
                sources.push(src);
            }
        }
        let shards: Vec<&ShardView<'_>> = sources
            .iter()
            .flat_map(|s| s.shards.iter().map(|sh| &sh.view))
            .collect();
        let mut built = shards
            .into_par_iter()
            .map(LevelIndex::new)
            .collect::<Vec<_>>()
            .into_iter();
        let datasets = sources
            .iter()
            .map(|s| (s.ds, built.by_ref().take(s.shards.len()).collect()))
            .collect();
        Interiors { datasets }
    }

    fn dataset(&self, ds: DatasetId) -> &[LevelIndex] {
        self.datasets
            .iter()
            .find(|(d, _)| *d == ds)
            .map_or(&[], |(_, v)| v.as_slice())
    }
}

impl LevelIndex {
    // The store orders records by base Hilbert index, so each level's records are already in that
    // level's Hilbert order: a stable split by level sorts them.
    fn new(view: &ShardView<'_>) -> LevelIndex {
        let (keys, rows) = view.interiors(0..u64::MAX);
        let level = |k: u64| (k & 0xff) as usize;
        let mut starts = [0; BASE_LEVEL as usize + 2];
        for &k in keys {
            starts[level(k) + 1] += 1;
        }
        for l in 1..starts.len() {
            starts[l] += starts[l - 1];
        }
        let mut at = starts;
        let mut hilbert = vec![0; keys.len()];
        let mut sorted = rows.to_vec();
        for (&k, &row) in keys.iter().zip(rows) {
            let l = level(k);
            let up = 2 * (u32::from(BASE_LEVEL) - l as u32);
            hilbert[at[l]] = ((k >> 8) >> up) as u32;
            sorted[at[l]] = row;
            at[l] += 1;
        }
        LevelIndex {
            hilbert,
            rows: sorted,
            starts,
        }
    }
}

// One world copy of a task's region: its base cells as Hilbert ranges, and the ranges of every
// level above, the ancestors of those cells.
struct CopyRanges {
    copy: i64,
    levels: Vec<Vec<Range<u64>>>,
}

impl<'s> Window<'s> {
    // The cells of `region` for every dataset a rule of `rules` reads.
    pub fn new(rules: &[Rule<'s>], region: WorldRect, interiors: &Interiors) -> Window<'s> {
        let copies: Vec<CopyRanges> = (region.min_x.div_euclid(WORLD)
            ..=(region.max_x - 1).div_euclid(WORLD))
            .map(|copy| {
                let local = WorldRect {
                    min_x: (region.min_x - copy * WORLD).max(0),
                    max_x: (region.max_x - copy * WORLD).min(WORLD),
                    ..region
                };
                let mut cells = Vec::new();
                hilbert_ranges(&local, BASE_LEVEL, &mut cells);
                let mut levels: Vec<Vec<Range<u64>>> = (0..BASE_LEVEL)
                    .map(|level| coarsen(&cells, 2 * u32::from(BASE_LEVEL - level)))
                    .collect();
                levels.push(cells);
                CopyRanges { copy, levels }
            })
            .collect();
        let mut datasets: Vec<DatasetWindow<'s>> = Vec::new();
        for rule in rules {
            for src in &rule.sources {
                if datasets.iter().any(|d| d.ds == src.ds) {
                    continue;
                }
                let index = interiors.dataset(src.ds);
                let mut w = DatasetWindow {
                    ds: src.ds,
                    cells: Vec::new(),
                    interiors: Vec::new(),
                };
                for c in &copies {
                    for (si, shard) in src.shards.iter().enumerate() {
                        for h in &c.levels[usize::from(BASE_LEVEL)] {
                            for view in shard.view.cells(h.clone()) {
                                let n = Node::from_hilbert(BASE_LEVEL, view.hilbert);
                                w.cells.push(WinCell {
                                    y: n.y,
                                    x: i64::from(n.x) + c.copy * CELLS,
                                    shard: si as u16,
                                    view,
                                });
                            }
                        }
                        let Some(ix) = index.get(si) else {
                            continue;
                        };
                        for (level, ranges) in (0..=BASE_LEVEL).zip(&c.levels) {
                            let at =
                                ix.starts[usize::from(level)]..ix.starts[usize::from(level) + 1];
                            let (hilbert, rows) = (&ix.hilbert[at.clone()], &ix.rows[at]);
                            for h in ranges {
                                let a = hilbert.partition_point(|&k| u64::from(k) < h.start);
                                let b = hilbert.partition_point(|&k| u64::from(k) < h.end);
                                for (&k, &row) in hilbert[a..b].iter().zip(&rows[a..b]) {
                                    w.interiors.push(WinInterior {
                                        shard: si as u16,
                                        node: Node::from_hilbert(level, u64::from(k)),
                                        copy: c.copy,
                                        row,
                                    });
                                }
                            }
                        }
                    }
                }
                w.cells.sort_unstable_by_key(|c| (c.y, c.x, c.shard));
                w.interiors.sort_unstable_by_key(|i| {
                    let n = i.node;
                    (n.z, n.y, n.x, i.copy, i.shard, i.row.feature, i.row.part)
                });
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

// The ranges of the ancestors `up / 2` levels above the cells of `cells`, ascending and merged.
fn coarsen(cells: &[Range<u64>], up: u32) -> Vec<Range<u64>> {
    let mut out: Vec<Range<u64>> = Vec::new();
    for h in cells {
        let r = h.start >> up..((h.end - 1) >> up) + 1;
        match out.last_mut() {
            Some(last) if last.end >= r.start => last.end = last.end.max(r.end),
            _ => out.push(r),
        }
    }
    out
}

impl<'s> DatasetWindow<'s> {
    // The interior records of every level whose node has a base row in y0..=y1, by index.
    pub fn interiors_in_rows(
        &self,
        y0: u32,
        y1: u32,
    ) -> impl Iterator<Item = (usize, &WinInterior)> {
        let all = &self.interiors;
        let mut start = 0;
        std::iter::from_fn(move || {
            let z = all.get(start)?.node.z;
            let end = start + all[start..].partition_point(|w| w.node.z == z);
            let up = u32::from(BASE_LEVEL - z);
            let level = &all[start..end];
            let a = level.partition_point(|w| w.node.y < y0 >> up);
            let b = level.partition_point(|w| w.node.y <= y1 >> up);
            let found = (start + a..start + b).zip(&level[a..b]);
            start = end;
            Some(found)
        })
        .flatten()
    }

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
fn hilbert_ranges(r: &WorldRect, level: u8, out: &mut Vec<Range<u64>>) {
    descend(Node::root(), 0, [false; 2], r, level, out);
}

// Node `n` at curve index `h`, with the curve's orientation there: whether `Node::hilbert` has swapped x and y and
// flipped both on the way down; children are visited in curve order.
fn descend(
    n: Node,
    h: u64,
    [swap, flip]: [bool; 2],
    r: &WorldRect,
    level: u8,
    out: &mut Vec<Range<u64>>,
) {
    let nr = n.rect();
    if !(nr.min_x < r.max_x && r.min_x < nr.max_x && nr.min_y < r.max_y && r.min_y < nr.max_y) {
        return;
    }
    let within =
        r.min_x <= nr.min_x && nr.max_x <= r.max_x && r.min_y <= nr.min_y && nr.max_y <= r.max_y;
    if n.z < level && !within {
        for (d, (rx, ry)) in (0u64..).zip([(false, false), (false, true), (true, true), (true, false)]) {
            let (bx, by) = (rx ^ flip, ry ^ flip);
            let (bx, by) = if swap { (by, bx) } else { (bx, by) };
            let child = Node {
                z: n.z + 1,
                x: 2 * n.x + u32::from(bx),
                y: 2 * n.y + u32::from(by),
            };
            let turn = [swap ^ !ry, flip ^ (!ry && rx)];
            descend(child, 4 * h + d, turn, r, level, out);
        }
        return;
    }
    let shift = 2 * u32::from(level - n.z);
    let h = h << shift..(h + 1) << shift;
    match out.last_mut() {
        Some(last) if last.end == h.start => last.end = h.end,
        _ => out.push(h),
    }
}
