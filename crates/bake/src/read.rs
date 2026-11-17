use std::ops::Range;

use kiln_core::{BASE_LEVEL, Frame, GeomKind, KeepZoom, Node, WorldRect};
use kiln_store::{Batch, CellRange, Store};

use crate::LayerZoomRule;
use crate::rule::margin;

const WORLD: i64 = 1 << 32;

// Tile + buffer + tolerance in unwrapped world units: x may extend past the world edge, y is clamped.
// A point layer with a label grid at this zoom reads whole label cells around the clip square.
pub fn read_region(rule: &LayerZoomRule, tile: Node) -> WorldRect {
    let mut r = grow(clip_rect(rule, tile), rule.margin);
    if let Some(grid) = &rule.label_grid {
        let down = |v: i64| ((v as f64 / grid.size).floor() * grid.size).floor() as i64;
        let up = |v: i64| ((v as f64 / grid.size).ceil() * grid.size).ceil() as i64;
        r = WorldRect {
            min_x: down(r.min_x),
            min_y: down(r.min_y),
            max_x: up(r.max_x),
            max_y: up(r.max_y),
        };
    }
    WorldRect {
        min_y: r.min_y.max(0),
        max_y: r.max_y.min(WORLD),
        ..r
    }
}

// Where the read level's geometry of a polygon is complete: the rectangle of the cells read, shrunk
// at a low read level by that level's tolerance and one grid step (PLAN 4.3 D).
pub(crate) fn complete_rect(store: &Store, rule: &LayerZoomRule, tile: Node) -> WorldRect {
    let r = read_region(rule, tile);
    let read_level = store.read_level(tile.z);
    let cell = 1i64 << (32 - u32::from(read_level));
    let cells = WorldRect {
        min_x: r.min_x.div_euclid(cell) * cell,
        min_y: r.min_y.div_euclid(cell) * cell,
        max_x: (r.max_x + cell - 1).div_euclid(cell) * cell,
        max_y: (r.max_y + cell - 1).div_euclid(cell) * cell,
    };
    let shrink = if read_level == BASE_LEVEL {
        0
    } else {
        let finest = store.manifest().limits.finest_tolerance_px;
        margin(finest, KeepZoom::threshold(read_level, 1.0))
    };
    grow(cells, -shrink)
}

// Tile + buffer in unwrapped world units, half-open: the square the unit clips to.
pub fn clip_rect(rule: &LayerZoomRule, tile: Node) -> WorldRect {
    grow(tile.rect(), rule.buffer)
}

fn grow(r: WorldRect, by: i64) -> WorldRect {
    WorldRect {
        min_x: r.min_x - by,
        min_y: r.min_y - by,
        max_x: r.max_x + by,
        max_y: r.max_y + by,
    }
}

// The unit's frame: the tile's origin.
pub(crate) fn unit_frame(tile: Node) -> Frame {
    let r = tile.rect();
    Frame {
        x: r.min_x,
        y: r.min_y,
    }
}

// One read of the unit: a cell range and the world copy it is read at (Frame::world_copy).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CellRead {
    pub cells: CellRange,
    pub copy: i64,
}

// The reads of a unit (read region per world copy, then interior-holding ancestors), in
// (copy, level, hilbert, dataset) order; every read has the unit's read level.
pub(crate) fn read_set(store: &Store, rule: &LayerZoomRule, tile: Node, out: &mut Vec<CellRead>) {
    out.clear();
    let region = read_region(rule, tile);
    let read_level = store.read_level(tile.z);
    // Interior records sit at their node's level; only polygon layers have them.
    let first_level = if rule.kind == GeomKind::Polygon {
        0
    } else {
        read_level
    };
    let mut ranges = Vec::new();
    for copy in region.min_x.div_euclid(WORLD)..=(region.max_x - 1).div_euclid(WORLD) {
        let local = WorldRect {
            min_x: (region.min_x - copy * WORLD).max(0),
            max_x: (region.max_x - copy * WORLD).min(WORLD),
            ..region
        };
        for level in first_level..=read_level {
            ranges.clear();
            hilbert_ranges(Node::root(), &local, level, &mut ranges);
            for h in &ranges {
                for s in &rule.select {
                    out.push(CellRead {
                        cells: CellRange {
                            read_level,
                            level,
                            h: h.clone(),
                            ds: s.ds,
                        },
                        copy,
                    });
                }
            }
        }
    }
}

// Appends every cell of the unit to `batch`, each in its world copy's frame; `copies` gets the copy of each cell.
pub(crate) fn read_unit(
    store: &Store,
    rule: &LayerZoomRule,
    tile: Node,
    reads: &mut Vec<CellRead>,
    batch: &mut Batch,
    copies: &mut Vec<i64>,
) {
    read_set(store, rule, tile, reads);
    batch.clear();
    copies.clear();
    let frame = unit_frame(tile);
    for r in reads.iter() {
        store.read(&r.cells, frame.world_copy(r.copy), batch);
        copies.resize(batch.cells.len(), r.copy);
    }
}

// Hilbert ranges at `level` of the nodes sharing area with `r`, ascending and merged.
fn hilbert_ranges(n: Node, r: &WorldRect, level: u8, out: &mut Vec<Range<u64>>) {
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
