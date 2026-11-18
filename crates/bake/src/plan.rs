use kiln_core::{BASE_LEVEL, DatasetId, GRID_SHIFT, Node, WorldRect, ZoomRange, project};
use kiln_store::{Extent, Store};

use crate::BakeOptions;
use crate::rule::Rules;

// A task's estimated work, in pieces under its node, stays under this.
const TASK_PIECES: u64 = 1 << 15;

// Every tile of zoom `zoom` under `node`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Task {
    pub zoom: u8,
    pub node: Node,
}

// The tasks of every zoom in TileID order: per zoom the quadtree is split until a node holds few
// enough pieces or is a tile.
pub(crate) fn plan(rules: &Rules<'_>, zooms: ZoomRange, bound: Option<WorldRect>) -> Vec<Task> {
    let index = PieceIndex::new(rules);
    let mut tasks = Vec::new();
    for zoom in zooms.min..=zooms.max {
        if !rules.at(zoom).is_empty() {
            split(&index, bound, Node::root(), zoom, &mut tasks);
        }
    }
    tasks
}

fn split(index: &PieceIndex, bound: Option<WorldRect>, node: Node, zoom: u8, out: &mut Vec<Task>) {
    if bound.is_some_and(|b| !overlaps(node.rect(), b)) {
        return;
    }
    if node.z == zoom || index.pieces(node) <= TASK_PIECES {
        out.push(Task { zoom, node });
        return;
    }
    for child in node.children() {
        split(index, bound, child, zoom, out);
    }
}

// Pieces per base cell of every dataset a rule reads, summed in Hilbert order.
struct PieceIndex {
    keys: Vec<u64>,
    // cum[i]: pieces in the cells before keys[i].
    cum: Vec<u64>,
}

impl PieceIndex {
    fn new(rules: &Rules<'_>) -> PieceIndex {
        let mut seen: Vec<DatasetId> = Vec::new();
        let mut cells: Vec<(u64, u64)> = Vec::new();
        for src in rules.zooms.iter().flatten().flat_map(|r| &r.sources) {
            if seen.contains(&src.ds) {
                continue;
            }
            seen.push(src.ds);
            for shard in &src.shards {
                cells.extend(
                    shard
                        .view
                        .cells(0..u64::MAX)
                        .map(|c| (c.hilbert, c.pieces.len() as u64)),
                );
            }
        }
        cells.sort_unstable();
        let mut cum = Vec::with_capacity(cells.len() + 1);
        let mut total = 0;
        for &(_, n) in &cells {
            cum.push(total);
            total += n;
        }
        cum.push(total);
        PieceIndex {
            keys: cells.into_iter().map(|(h, _)| h).collect(),
            cum,
        }
    }

    // Pieces in the base cells under `node`; below the base level, those of its base cell.
    fn pieces(&self, node: Node) -> u64 {
        let n = node.ancestor(BASE_LEVEL);
        let shift = 2 * u32::from(BASE_LEVEL - n.z);
        let (a, b) = (n.hilbert() << shift, (n.hilbert() + 1) << shift);
        let i = self.keys.partition_point(|&k| k < a);
        let j = self.keys.partition_point(|&k| k < b);
        self.cum[j] - self.cum[i]
    }
}

// The bake's zooms: the option, else 0 up to the highest zoom any layer has a rule at.
pub(crate) fn zoom_range(opts: &BakeOptions, rules: &Rules<'_>) -> ZoomRange {
    opts.zooms.unwrap_or_else(|| ZoomRange {
        min: 0,
        max: (0..rules.zooms.len())
            .rev()
            .find(|&z| !rules.zooms[z].is_empty())
            .unwrap_or(0) as u8,
    })
}

// The world rectangle the bake covers: the option, else the store's extent; None = everything.
pub(crate) fn bake_bound(opts: &BakeOptions, store: &Store) -> Option<WorldRect> {
    let bbox = opts.bbox.or(match store.manifest().extent {
        Extent::Bbox(b) => Some(b),
        Extent::Planet => None,
    })?;
    const WORLD: f64 = 4_294_967_296.0;
    let x = |lon: f64| ((lon + 180.0) / 360.0 * WORLD) as i64;
    let top_left = project(bbox.min_lon, bbox.max_lat);
    let bottom_right = project(bbox.max_lon, bbox.min_lat);
    Some(WorldRect {
        min_x: x(bbox.min_lon),
        min_y: i64::from(top_left.y),
        max_x: x(bbox.max_lon) + 1,
        max_y: i64::from(bottom_right.y) + (1 << GRID_SHIFT),
    })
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
