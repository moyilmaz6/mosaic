use std::ops::Range;

use kiln_core::{BASE_LEVEL, DatasetId, Node, WorldRect};
use kiln_store::{CellView, InteriorRow, ShardView};
use rayon::prelude::*;

use crate::bind::BoundProfile;
use crate::rule::{Rule, Source};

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
    // Shards whose cells were read, summed over datasets and world copies.
    pub shards: u64,
}

// The level of the shard directory: a z8 Hilbert index fits the 16 bits above a shard index.
const DIR_LEVEL: u8 = 8;
const _: () = assert!(DIR_LEVEL <= BASE_LEVEL && 2 * DIR_LEVEL as u32 <= 16);

// Per dataset, built once per bake: which shards hold cells under each DIR_LEVEL node, and every
// shard's interior records merged by level, then Hilbert index at that level.
pub(crate) struct Interiors {
    datasets: Vec<DatasetIndex>,
}

struct DatasetIndex {
    ds: DatasetId,
    // Sorted, distinct: (Hilbert index at DIR_LEVEL) << 16 | shard index.
    dir: Vec<u32>,
    interiors: LevelIndex,
}

struct LevelIndex {
    hilbert: Vec<u32>,
    rows: Vec<InteriorRow>,
    shards: Vec<u16>,
    // Level l is `starts[l]..starts[l + 1]`.
    starts: [usize; BASE_LEVEL as usize + 2],
}

// One shard's part of its dataset's index.
struct ShardIndex {
    dir: Vec<u32>,
    // (level, Hilbert index at that level, shard, row).
    interiors: Vec<(u8, u32, u16, InteriorRow)>,
}

impl Interiors {
    // Shard indexes are positions in `Source::shards`, which every rule lists in store order.
    pub fn new(rules: &BoundProfile<'_>) -> Interiors {
        let mut sources: Vec<&Source<'_>> = Vec::new();
        for src in rules.zooms.iter().flatten().flat_map(|r| &r.sources) {
            match sources.iter().find(|s| s.ds == src.ds) {
                None => sources.push(src),
                Some(first) => assert!(
                    first.shards.len() == src.shards.len()
                        && first
                            .shards
                            .iter()
                            .zip(&src.shards)
                            .all(|(a, b)| std::ptr::eq(a.view.entry, b.view.entry)),
                    "{}: rules list the dataset's shards in different orders",
                    src.ds
                ),
            }
        }
        let datasets = sources
            .into_par_iter()
            .map(|src| {
                assert!(
                    src.shards.len() <= 1 << 16,
                    "{}: {} shards; the shard directory holds at most 65,536",
                    src.ds,
                    src.shards.len()
                );
                let parts: Vec<ShardIndex> = src
                    .shards
                    .par_iter()
                    .enumerate()
                    .map(|(si, sh)| ShardIndex::new(si as u16, &sh.view))
                    .collect();
                DatasetIndex::new(src.ds, parts)
            })
            .collect();
        Interiors { datasets }
    }

    // Its resident size.
    pub fn bytes(&self) -> u64 {
        let vec = |len: usize, item: usize| (len * item) as u64;
        self.datasets
            .iter()
            .map(|d| {
                let ix = &d.interiors;
                vec(d.dir.capacity(), size_of::<u32>())
                    + vec(ix.hilbert.capacity(), size_of::<u32>())
                    + vec(ix.rows.capacity(), size_of::<InteriorRow>())
                    + vec(ix.shards.capacity(), size_of::<u16>())
            })
            .sum()
    }

    // Every dataset a rule reads is indexed.
    fn dataset(&self, ds: DatasetId) -> &DatasetIndex {
        self.datasets
            .iter()
            .find(|d| d.ds == ds)
            .expect("the index covers every rule's datasets")
    }
}

impl ShardIndex {
    fn new(si: u16, view: &ShardView<'_>) -> ShardIndex {
        let up = 2 * u32::from(BASE_LEVEL - DIR_LEVEL);
        let mut dir: Vec<u32> = Vec::new();
        for &k in view.cell_keys() {
            let key = ((k >> up) as u32) << 16 | u32::from(si);
            if dir.last() != Some(&key) {
                dir.push(key);
            }
        }
        let (keys, rows) = view.interiors(0..u64::MAX);
        let interiors = keys
            .iter()
            .zip(rows)
            .map(|(&k, &row)| {
                let l = (k & 0xff) as u8;
                let up = 2 * u32::from(BASE_LEVEL - l);
                (l, ((k >> 8) >> up) as u32, si, row)
            })
            .collect();
        ShardIndex { dir, interiors }
    }
}

impl DatasetIndex {
    fn new(ds: DatasetId, parts: Vec<ShardIndex>) -> DatasetIndex {
        let mut dir: Vec<u32> = parts.iter().flat_map(|p| p.dir.iter().copied()).collect();
        dir.sort_unstable();
        dir.dedup();
        let mut all: Vec<(u8, u32, u16, InteriorRow)> =
            parts.into_iter().flat_map(|p| p.interiors).collect();
        all.par_sort_unstable_by_key(|&(l, h, si, r)| (l, h, si, r.feature, r.part));
        let mut starts = [0; BASE_LEVEL as usize + 2];
        for &(l, ..) in &all {
            starts[usize::from(l) + 1] += 1;
        }
        for l in 1..starts.len() {
            starts[l] += starts[l - 1];
        }
        DatasetIndex {
            ds,
            dir,
            interiors: LevelIndex {
                hilbert: all.iter().map(|e| e.1).collect(),
                shards: all.iter().map(|e| e.2).collect(),
                rows: all.iter().map(|e| e.3).collect(),
                starts,
            },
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
        let mut window = Window {
            datasets: Vec::new(),
            shards: 0,
        };
        let mut found: Vec<u16> = Vec::new();
        for rule in rules {
            for src in &rule.sources {
                if window.datasets.iter().any(|d| d.ds == src.ds) {
                    continue;
                }
                let index = interiors.dataset(src.ds);
                let mut w = DatasetWindow {
                    ds: src.ds,
                    cells: Vec::new(),
                    interiors: Vec::new(),
                };
                for c in &copies {
                    found.clear();
                    for h in &c.levels[usize::from(DIR_LEVEL)] {
                        let a = index.dir.partition_point(|&k| u64::from(k >> 16) < h.start);
                        let b = index.dir.partition_point(|&k| u64::from(k >> 16) < h.end);
                        found.extend(index.dir[a..b].iter().map(|&k| k as u16));
                    }
                    found.sort_unstable();
                    found.dedup();
                    window.shards += found.len() as u64;
                    for &si in &found {
                        let shard = &src.shards[usize::from(si)].view;
                        let mut ahead = 0..0;
                        for h in &c.levels[usize::from(BASE_LEVEL)] {
                            let span = shard.cell_span(h.clone());
                            if span.start != ahead.end {
                                shard.will_need(ahead);
                                ahead = span.start..span.start;
                            }
                            ahead.end = span.end;
                            for view in span.map(|i| shard.cell(i)) {
                                let n = Node::from_hilbert(BASE_LEVEL, view.hilbert);
                                w.cells.push(WinCell {
                                    y: n.y,
                                    x: i64::from(n.x) + c.copy * CELLS,
                                    shard: si,
                                    view,
                                });
                            }
                        }
                        shard.will_need(ahead);
                    }
                    let ix = &index.interiors;
                    for (level, ranges) in (0..=BASE_LEVEL).zip(&c.levels) {
                        let base = ix.starts[usize::from(level)];
                        let hilbert = &ix.hilbert[base..ix.starts[usize::from(level) + 1]];
                        for h in ranges {
                            let a = hilbert.partition_point(|&k| u64::from(k) < h.start);
                            let b = hilbert.partition_point(|&k| u64::from(k) < h.end);
                            for i in base + a..base + b {
                                w.interiors.push(WinInterior {
                                    shard: ix.shards[i],
                                    node: Node::from_hilbert(level, u64::from(ix.hilbert[i])),
                                    copy: c.copy,
                                    row: ix.rows[i],
                                });
                            }
                        }
                    }
                }
                w.cells.sort_unstable_by_key(|c| (c.y, c.x, c.shard));
                w.interiors.sort_unstable_by_key(|i| {
                    let n = i.node;
                    (n.z, n.y, n.x, i.copy, i.shard, i.row.feature, i.row.part)
                });
                window.datasets.push(w);
            }
        }
        window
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
        for (d, (rx, ry)) in
            (0u64..).zip([(false, false), (false, true), (true, true), (true, false)])
        {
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
