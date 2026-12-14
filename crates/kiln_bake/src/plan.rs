use std::cmp::Reverse;
use std::mem::size_of;

use kiln_core::{BASE_LEVEL, Bbox, DatasetId, GRID_SHIFT, Node, WorldRect, ZoomRange, project};
use kiln_store::{BLOCK, CellView, Extent, Store};
use rayon::prelude::*;

use crate::BakePart;
use crate::bind::BoundProfile;
use crate::relief::RELIEF_SOURCES;
use crate::rule::{Rule, ShardRule};
use crate::window::{WinCell, WinInterior};

const TASK_PIECES: u64 = 1 << 15;
const CELL_BYTES: u64 = size_of::<WinCell<'_>>() as u64;
const INTERIOR_BYTES: u64 = size_of::<WinInterior>() as u64;
const PIECE_BYTES: u64 = 256;
const OUT_BYTES_PER_PIECE: u64 = 24;
const TASK_BYTES: u64 = TASK_PIECES * (PIECE_BYTES + OUT_BYTES_PER_PIECE);
// At a relief zoom a task is at most this many zooms above its tiles, so it holds at most 64.
const RELIEF_TASK_DEPTH: u8 = 3;
const RELIEF_TASK_BYTES: u64 = RELIEF_SOURCES as u64 * (256 << 10);

// Every tile of zoom `zoom` under `node`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Task {
    pub zoom: u8,
    pub node: Node,
    pub index: usize,
    // Estimated memory while it runs.
    pub bytes: u64,
    pub pieces: u64,
}

// Every task's node lies under a tile of zoom `top`, so tasks of parts whose boxes are tile-aligned there never nest.
pub(crate) fn plan(
    rules: &BoundProfile<'_>,
    zooms: ZoomRange,
    bound: Option<WorldRect>,
    top: u8,
) -> Vec<Task> {
    let mut tasks = Vec::new();
    for zoom in zooms.min..=zooms.max {
        let zr = rules.at(zoom);
        let relief = rules.relief_at(zoom).is_some();
        if !zr.is_empty() || relief {
            let index = PieceIndex::new(zr, zoom);
            for node in tiles_in(top.min(zoom), bound) {
                split(&index, bound, node, zoom, relief, &mut tasks);
            }
        }
    }
    tasks
}

fn split(
    index: &PieceIndex,
    bound: Option<WorldRect>,
    node: Node,
    zoom: u8,
    relief: bool,
    out: &mut Vec<Task>,
) {
    if bound.is_some_and(|b| !overlaps(node.rect(), b)) {
        return;
    }
    let bytes = index.bytes(node);
    let shallow = !relief || zoom - node.z <= RELIEF_TASK_DEPTH;
    if node.z == zoom || (bytes <= TASK_BYTES && shallow) {
        out.push(Task {
            zoom,
            node,
            index: out.len(),
            bytes: bytes + if relief { RELIEF_TASK_BYTES } else { 0 },
            pieces: index.pieces(node),
        });
        return;
    }
    for child in node.children() {
        split(index, bound, child, zoom, relief, out);
    }
}

pub(crate) fn run_order(tasks: &[Task]) -> Vec<Task> {
    let (mut heavy, mut rest): (Vec<Task>, Vec<Task>) = tasks
        .iter()
        .partition(|t| t.node.z == t.zoom && t.pieces > TASK_PIECES);
    heavy.sort_unstable_by_key(|t| (Reverse(t.pieces), t.index));
    rest.sort_unstable_by_key(|t| (curve(t.node), t.zoom, t.index));
    heavy.extend(rest);
    heavy
}

pub(crate) fn curve(node: Node) -> u64 {
    node.hilbert() << (2 * (31 - u32::from(node.z)))
}

struct PieceIndex {
    level: u8,
    reach: i64,
    keys: Vec<u64>,
    pieces: Vec<u64>,
    window: Vec<u64>,
}

impl PieceIndex {
    fn new(zr: &[Rule<'_>], zoom: u8) -> PieceIndex {
        let level = zoom.min(BASE_LEVEL);
        let reach = zr.iter().map(|r| r.buffer + r.margin).max().unwrap_or(0);
        let mut seen: Vec<DatasetId> = Vec::new();
        let mut shards: Vec<(&Rule<'_>, &ShardRule<'_>, bool)> = Vec::new();
        for rule in zr {
            for src in &rule.sources {
                let window = !seen.contains(&src.ds);
                if window {
                    seen.push(src.ds);
                }
                shards.extend(src.shards.iter().map(|sh| (rule, sh, window)));
            }
        }
        let up = 2 * u32::from(BASE_LEVEL - level);
        let mut cells: Vec<(u64, u64, u64)> = shards
            .par_iter()
            .flat_map_iter(|&(rule, shard, window)| shard_cells(rule, shard, window, up))
            .collect();
        cells.sort_unstable();
        let mut merged: Vec<(u64, u64, u64)> = Vec::with_capacity(cells.len());
        for c in cells {
            match merged.last_mut() {
                Some(m) if m.0 == c.0 => (m.1, m.2) = (m.1 + c.1, m.2 + c.2),
                _ => merged.push(c),
            }
        }
        let mut pieces = Vec::with_capacity(merged.len() + 1);
        let mut window = Vec::with_capacity(merged.len() + 1);
        let (mut p, mut w) = (0, 0);
        for &(_, n, b) in &merged {
            pieces.push(p);
            window.push(w);
            (p, w) = (p + n, w + b);
        }
        pieces.push(p);
        window.push(w);
        PieceIndex {
            level,
            reach,
            keys: merged.into_iter().map(|m| m.0).collect(),
            pieces,
            window,
        }
    }

    fn range(&self, node: Node) -> (usize, usize) {
        let n = node.ancestor(self.level);
        let shift = 2 * u32::from(self.level - n.z);
        let (a, b) = (n.hilbert() << shift, (n.hilbert() + 1) << shift);
        let i = self.keys.partition_point(|&k| k < a);
        let j = self.keys.partition_point(|&k| k < b);
        (i, j)
    }

    fn pieces(&self, node: Node) -> u64 {
        let (i, j) = self.range(node);
        self.pieces[j] - self.pieces[i]
    }

    fn bytes(&self, node: Node) -> u64 {
        let (i, j) = self.range(node);
        let side = 1u128 << (32 - u32::from(node.z));
        let grown = side + 2 * self.reach as u128;
        let window = u128::from(self.window[j] - self.window[i]) * grown * grown / (side * side);
        let pieces = u128::from(self.pieces[j] - self.pieces[i])
            * u128::from(PIECE_BYTES + OUT_BYTES_PER_PIECE);
        u64::try_from(window + pieces).unwrap_or(u64::MAX)
    }
}

fn shard_cells(
    rule: &Rule<'_>,
    shard: &ShardRule<'_>,
    window: bool,
    up: u32,
) -> Vec<(u64, u64, u64)> {
    let view = &shard.view;
    let cells = view.cell_keys().len() as u64;
    let per_cell = if window && cells > 0 {
        CELL_BYTES + INTERIOR_BYTES * view.interiors(0..u64::MAX).0.len() as u64 / cells
    } else {
        0
    };
    let mut out: Vec<(u64, u64, u64)> = Vec::new();
    for cell in view.cells(0..u64::MAX) {
        let key = cell.hilbert >> up;
        let n = gathered(rule, shard, &cell);
        match out.last_mut() {
            Some(o) if o.0 == key => (o.1, o.2) = (o.1 + n, o.2 + per_cell),
            _ => out.push((key, n, per_cell)),
        }
    }
    out
}

fn gathered(rule: &Rule<'_>, shard: &ShardRule<'_>, cell: &CellView<'_>) -> u64 {
    let (mut start, mut block, mut n) = (0usize, 0usize, 0usize);
    for run in cell.runs {
        let (first, ordinary, end) = (start, run.ordinary as usize, run.end as usize);
        let blocks = block..block + (ordinary - first).div_ceil(BLOCK);
        (start, block) = (end, blocks.end);
        let Some(cut) = rule.run_cut(shard, run.class) else {
            continue;
        };
        n += cell.block_keep[blocks]
            .iter()
            .enumerate()
            .filter(|(_, k)| k.present(cut.part_t))
            .map(|(j, _)| BLOCK.min(ordinary - first - j * BLOCK))
            .sum::<usize>()
            + (end - ordinary);
    }
    n as u64
}

// The part's zooms: the option, else 0 up to the highest zoom any layer has a rule at, relief included.
pub(crate) fn zoom_range(part: &BakePart, rules: &BoundProfile<'_>) -> ZoomRange {
    part.zooms.unwrap_or_else(|| {
        let rules_max = (0..rules.zooms.len())
            .rev()
            .find(|&z| !rules.zooms[z].is_empty())
            .unwrap_or(0) as u8;
        ZoomRange {
            min: 0,
            max: rules_max.max(rules.relief.map_or(0, |r| r.max_zoom)),
        }
    })
}

// The world rectangle the part covers: its box, else the store's extent; None = everything.
pub(crate) fn bake_bound(part: &BakePart, store: &Store) -> Option<WorldRect> {
    bound_of(part.bbox, &store.manifest().extent)
}

// Half open, so a box on tile edges holds exactly its tiles; never empty.
pub(crate) fn bound_of(bbox: Option<Bbox>, extent: &Extent) -> Option<WorldRect> {
    let bbox = bbox.or(match extent {
        Extent::Bbox(b) => Some(*b),
        Extent::Planet => None,
    })?;
    let r = world_box(bbox);
    Some(WorldRect {
        max_x: r.max_x.max(r.min_x + 1),
        max_y: r.max_y.max(r.min_y + (1 << GRID_SHIFT)),
        ..r
    })
}

pub(crate) fn store_extent(store: &Store) -> Option<WorldRect> {
    let Extent::Bbox(bbox) = store.manifest().extent else {
        return None;
    };
    let r = world_box(bbox);
    Some(WorldRect {
        min_x: r.min_x + 1,
        min_y: r.min_y + (1 << GRID_SHIFT),
        ..r
    })
}

fn world_box(bbox: Bbox) -> WorldRect {
    const WORLD: f64 = 4_294_967_296.0;
    let x = |lon: f64| ((lon + 180.0) / 360.0 * WORLD) as i64;
    let top_left = project(bbox.min_lon, bbox.max_lat);
    let bottom_right = project(bbox.max_lon, bbox.min_lat);
    WorldRect {
        min_x: x(bbox.min_lon),
        min_y: i64::from(top_left.y),
        max_x: x(bbox.max_lon),
        max_y: i64::from(bottom_right.y),
    }
}

// The tiles of zoom `z` the bake writes within `bound`.
pub(crate) fn tiles_in(z: u8, bound: Option<WorldRect>) -> impl Iterator<Item = Node> {
    let (shift, last) = (32 - u32::from(z), (1i64 << z) - 1);
    let (x, y) = match bound {
        None => ((0, last), (0, last)),
        Some(b) => (
            (
                (b.min_x >> shift).clamp(0, last),
                ((b.max_x - 1) >> shift).clamp(0, last),
            ),
            (
                (b.min_y >> shift).clamp(0, last),
                ((b.max_y - 1) >> shift).clamp(0, last),
            ),
        ),
    };
    (y.0..=y.1)
        .flat_map(move |ty| {
            (x.0..=x.1).map(move |tx| Node {
                z,
                x: tx as u32,
                y: ty as u32,
            })
        })
        .filter(move |t| bound.is_none_or(|b| overlaps(t.rect(), b)))
}

pub(crate) fn overlaps(a: WorldRect, b: WorldRect) -> bool {
    a.min_x < b.max_x && b.min_x < a.max_x && a.min_y < b.max_y && b.min_y < a.max_y
}

pub(crate) fn contains(outer: WorldRect, inner: WorldRect) -> bool {
    outer.min_x <= inner.min_x
        && outer.min_y <= inner.min_y
        && inner.max_x <= outer.max_x
        && inner.max_y <= outer.max_y
}
