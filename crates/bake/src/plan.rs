use std::ops::Range;

use kiln_core::{DatasetId, ItemId, Node, WorldRect, ZoomRange, project};
use kiln_store::{CellRange, Extent, Piece, Store};

use crate::{BakeOptions, LayerZoomRule, RuleSet, read_region};

const VERTEX_BYTES: u64 = 14;
const PIECE_BYTES: u64 = std::mem::size_of::<Piece>() as u64;
const ESTIMATE_DEPTH: u8 = 2;

// Work items in Hilbert order; every tile of the bake belongs to exactly one.
pub fn plan(store: &Store, rules: &RuleSet, opts: &BakeOptions) -> Vec<ItemId> {
    let zooms = zoom_range(opts, rules);
    let active: Vec<Active> = (zooms.min..=zooms.max)
        .map(|z| Active::new(rules, store, z))
        .collect();
    let mut suffix: Vec<Vec<DatasetId>> = vec![Vec::new(); active.len()];
    let mut seen = Vec::new();
    for (i, a) in active.iter().enumerate().rev() {
        seen.extend_from_slice(&a.datasets);
        seen.sort_unstable();
        seen.dedup();
        suffix[i].clone_from(&seen);
    }
    let threads = opts.resources.threads().max(1) as u64;
    let mut planner = Planner {
        store,
        bound: bake_bound(opts, store),
        zooms,
        budget: (opts.resources.memory_mb() << 20) / threads,
        active,
        suffix,
        items: Vec::new(),
    };
    planner.split(Node::root(), zooms.min);
    planner.items
}

struct Planner<'a> {
    store: &'a Store,
    bound: Option<WorldRect>,
    zooms: ZoomRange,
    budget: u64,
    active: Vec<Active<'a>>,
    // Datasets of every zoom from this zoom up.
    suffix: Vec<Vec<DatasetId>>,
    items: Vec<ItemId>,
}

impl Planner<'_> {
    // `node` is at or above `start`: it covers one tile of `start` or more.
    fn split(&mut self, node: Node, start: u8) {
        if self.bound.is_some_and(|b| !overlaps(node.rect(), b)) {
            return;
        }
        let end = self.zooms.max;
        let single = node.z == start && start == end;
        if single || self.estimate(node, start) <= self.budget {
            self.items.push(ItemId {
                node,
                start_zoom: start,
                end_zoom: end,
            });
        } else if node.z < start {
            for child in node.children() {
                self.split(child, start);
            }
        } else {
            self.items.push(ItemId {
                node,
                start_zoom: start,
                end_zoom: start,
            });
            for child in node.children() {
                self.split(child, start + 1);
            }
        }
    }

    // Bytes of the base cells that an item of (node, start..end) reads, margin included.
    fn estimate(&self, node: Node, start: u8) -> u64 {
        let i = usize::from(start - self.zooms.min);
        let Some(first) = self.active[i..].iter().find(|a| !a.layers.is_empty()) else {
            return 0;
        };
        let (Some(region), Some(last)) = (first.region(node), self.active.last()) else {
            return 0;
        };
        let gz = last.level.min(node.z + ESTIMATE_DEPTH);
        let mut bytes = 0;
        for h in ranges(region, gz, last.level) {
            for &ds in &self.suffix[i] {
                let cells = CellRange {
                    read_level: last.level,
                    level: last.level,
                    h: h.clone(),
                    ds,
                };
                bytes += self
                    .store
                    .cells(&cells)
                    .map(|c| c.vertices * VERTEX_BYTES + u64::from(c.pieces) * PIECE_BYTES)
                    .sum::<u64>();
            }
        }
        bytes
    }
}

// The layers with a rule at one zoom, and the cells their units read.
pub(crate) struct Active<'a> {
    pub z: u8,
    // (profile layer index, rule), in layer order.
    pub layers: Vec<(u16, &'a LayerZoomRule)>,
    pub datasets: Vec<DatasetId>,
    pub level: u8,
}

impl<'a> Active<'a> {
    pub fn new(rules: &'a RuleSet, store: &Store, z: u8) -> Active<'a> {
        let layers: Vec<_> = (0..rules.layer_count())
            .filter_map(|layer| Some((layer as u16, rules.rule(layer, z)?)))
            .collect();
        let mut datasets: Vec<DatasetId> = layers
            .iter()
            .flat_map(|(_, rule)| rule.select.iter().map(|s| s.ds))
            .filter(|ds| store.manifest().datasets.contains_key(ds))
            .collect();
        datasets.sort_unstable();
        datasets.dedup();
        Active {
            z,
            layers,
            datasets,
            level: store.read_level(z),
        }
    }

    // `node` plus the margin of the widest layer of this zoom.
    pub fn region(&self, node: Node) -> Option<WorldRect> {
        self.layers
            .iter()
            .map(|(_, rule)| read_region(rule, node))
            .reduce(|a, b| WorldRect {
                min_x: a.min_x.min(b.min_x),
                min_y: a.min_y.min(b.min_y),
                max_x: a.max_x.max(b.max_x),
                max_y: a.max_y.max(b.max_y),
            })
    }

    // Whether any layer of this zoom has pieces in the cells under `node` and its margin; false means
    // every tile under `node` at this zoom has the same unit per layer.
    pub fn busy(&self, store: &Store, node: Node) -> bool {
        let Some(region) = self.region(node) else {
            return false;
        };
        let level = self.level;
        let gz = self.z.min(node.z + 1);
        ranges(region, gz, level).into_iter().any(|h| {
            self.datasets.iter().any(|&ds| {
                let cells = CellRange {
                    read_level: level,
                    level,
                    h: h.clone(),
                    ds,
                };
                store.cells(&cells).any(|c| c.pieces > 0)
            })
        })
    }
}

// Hilbert ranges at `level` of the cells under the tiles of zoom `gz` that overlap `region`.
fn ranges(region: WorldRect, gz: u8, level: u8) -> Vec<Range<u64>> {
    let n = 1i64 << gz;
    let size = 1i64 << (32 - u32::from(gz));
    let x0 = region.min_x.div_euclid(size);
    let x1 = (region.max_x - 1).div_euclid(size).min(x0 + n - 1);
    let y0 = region.min_y.div_euclid(size).max(0);
    let y1 = (region.max_y - 1).div_euclid(size).min(n - 1);
    let mut out = Vec::new();
    for ty in y0..=y1 {
        for tx in x0..=x1 {
            let node = Node {
                z: gz,
                x: tx.rem_euclid(n) as u32,
                y: ty as u32,
            };
            out.push(if gz <= level {
                let shift = 2 * u32::from(level - gz);
                let h = node.hilbert();
                (h << shift)..((h + 1) << shift)
            } else {
                let h = node.ancestor(level).hilbert();
                h..h + 1
            });
        }
    }
    out.sort_unstable_by_key(|r| r.start);
    out.dedup();
    out
}

// The bake's zooms: the option, else 0 up to the highest zoom any layer has a rule at.
pub(crate) fn zoom_range(opts: &BakeOptions, rules: &RuleSet) -> ZoomRange {
    opts.zooms.unwrap_or_else(|| ZoomRange {
        min: 0,
        max: (0..=30)
            .rev()
            .find(|&z| (0..rules.layer_count()).any(|l| rules.rule(l, z).is_some()))
            .unwrap_or(0),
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
        max_y: i64::from(bottom_right.y) + (1 << kiln_core::GRID_SHIFT),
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
