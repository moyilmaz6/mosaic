use std::ops::Range;
use std::path::Path;

use kiln_core::report::Counters;
use kiln_core::{ItemId, Node, WorldRect};
use kiln_mlt::encode_layer;
use kiln_pmtiles::{ItemWriter, UnitBytes};
use rayon::prelude::*;

use crate::cache::{key_of, key_prefix};
use crate::plan::{Active, bake_bound, contains, overlaps};
use crate::read::{CellRead, read_set};
use crate::{BakeCtx, Result, Scratch, Unit, compute_unit};

// Runs whose units are computed in parallel before they are written in order; bounds the encoded
// bytes held per item, never the output.
const BATCH_RUNS: usize = 512;

// Pure: writes the item's outputs for every zoom; done = its outputs exist. One zoom at a time, so an
// item holds one ItemWriter's files open, whatever its zoom span. The tiles of a zoom are found by a
// quadtree walk, computed in parallel and written in Hilbert order.
pub fn bake_item(ctx: &BakeCtx, item: ItemId) -> Result<Counters> {
    let bound = bake_bound(&ctx.opts, &ctx.store);
    let mut counters = Counters::new();
    let mut runs = Vec::new();
    for z in item.start_zoom..=item.end_zoom {
        let zoom = Zoom::new(ctx, z);
        runs.clear();
        zoom.descend(ctx, bound, item.node, &mut runs);
        let mut writer = ItemWriter::create(&ctx.work, item, z)?;
        for batch in runs.chunks(BATCH_RUNS) {
            let tiles: Vec<(Tile, Counters)> = batch
                .par_iter()
                .map_init(TileScratch::default, |scratch, &node| {
                    let first =
                        Node::from_hilbert(z, node.hilbert() << (2 * u32::from(z - node.z)));
                    zoom.units(ctx, first, scratch)
                })
                .collect();
            for (&node, (tile, c)) in batch.iter().zip(&tiles) {
                merge_counters(&mut counters, c);
                let units = tile.units();
                if !units.is_empty() {
                    writer.push_run(node, z, &units)?;
                }
            }
        }
        writer.finish()?;
    }
    Ok(counters)
}

// Whether every zoom of the item has its outputs.
pub(crate) fn is_done(work: &Path, item: ItemId) -> bool {
    (item.start_zoom..=item.end_zoom).all(|z| ItemWriter::is_done(work, item, z))
}

fn bump(counters: &mut Counters, name: &'static str) {
    *counters.entry(name).or_default() += 1;
}

pub(crate) fn merge_counters(into: &mut Counters, from: &Counters) {
    for (name, n) in from {
        *into.entry(name).or_default() += n;
    }
}

// The layers of one zoom and the tile-independent start of each layer's unit keys.
struct Zoom<'a> {
    active: Active<'a>,
    prefixes: Vec<blake3::Hasher>,
}

impl<'a> Zoom<'a> {
    fn new(ctx: &'a BakeCtx, z: u8) -> Zoom<'a> {
        let active = Active::new(&ctx.rules, &ctx.store, z);
        let prefixes = active
            .layers
            .iter()
            .map(|&(_, rule)| key_prefix(&ctx.build, rule))
            .collect();
        Zoom { active, prefixes }
    }

    // The runs of this zoom under `node` in Hilbert order: a node with no pieces in it and its margin
    // is one run; the rest descend to tiles, so work follows the boundary.
    fn descend(&self, ctx: &BakeCtx, bound: Option<WorldRect>, node: Node, out: &mut Vec<Node>) {
        let whole = match bound {
            None => true,
            Some(bound) => {
                if !overlaps(node.rect(), bound) {
                    return;
                }
                contains(bound, node.rect())
            }
        };
        if node.z == self.active.z || (whole && !self.active.busy(&ctx.store, node)) {
            out.push(node);
            return;
        }
        for child in node.children() {
            self.descend(ctx, bound, child, out);
        }
    }

    // The tile's non-empty units in layer order: copied from the cache on an equal key, else
    // computed and encoded. A unit that reads no cell is empty without being computed.
    fn units(&self, ctx: &BakeCtx, tile: Node, scratch: &mut TileScratch) -> (Tile, Counters) {
        let mut out = Tile::default();
        let mut counters = Counters::new();
        for (&(layer, rule), prefix) in self.active.layers.iter().zip(&self.prefixes) {
            read_set(&ctx.store, rule, tile, &mut scratch.reads);
            let (key, any) = key_of(prefix, &ctx.store, &scratch.reads);
            if !any {
                bump(&mut counters, "units.empty");
                continue;
            }
            let start = out.bytes.len();
            let cached = ctx.cache.as_ref().and_then(|cache| {
                let (old, bytes) =
                    cache.unit(tile.tile_id(), ctx.rules.layer_name(usize::from(layer)))?;
                (*old == key).then_some(bytes)
            });
            let key = if let Some(bytes) = cached {
                out.bytes.extend_from_slice(bytes);
                bump(&mut counters, "units.cached");
                Some(key)
            } else {
                let (unit, unit_counters) = compute_unit(&ctx.store, rule, tile, &mut scratch.unit);
                merge_counters(&mut counters, &unit_counters);
                let (cols, key, name) = match unit {
                    Unit::Empty => {
                        bump(&mut counters, "units.empty");
                        continue;
                    }
                    Unit::Fill(cols) => (cols, None, "units.fill"),
                    Unit::Data(cols) => (cols, Some(key), "units.computed"),
                };
                encode_layer(&cols, &mut out.bytes);
                bump(&mut counters, name);
                key
            };
            out.spans.push(Span {
                layer,
                key,
                range: start..out.bytes.len(),
            });
        }
        (out, counters)
    }
}

// One thread's buffers for the units of a tile.
#[derive(Default)]
struct TileScratch {
    unit: Scratch,
    reads: Vec<CellRead>,
}

struct Span {
    layer: u16,
    key: Option<[u8; 16]>,
    range: Range<usize>,
}

// The encoded units of one tile, laid end to end; `spans` says whose.
#[derive(Default)]
struct Tile {
    bytes: Vec<u8>,
    spans: Vec<Span>,
}

impl Tile {
    fn units(&self) -> Vec<UnitBytes<'_>> {
        self.spans
            .iter()
            .map(|s| UnitBytes {
                layer: s.layer,
                key: s.key,
                bytes: &self.bytes[s.range.clone()],
            })
            .collect()
    }
}
