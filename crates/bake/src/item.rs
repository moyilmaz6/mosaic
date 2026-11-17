use std::ops::Range;
use std::path::Path;

use kiln_core::report::Counters;
use kiln_core::{ItemId, Node, WorldRect};
use kiln_mlt::encode_layer;
use kiln_pmtiles::{ItemWriter, UnitBytes};

use crate::plan::{Active, bake_bound, contains, overlaps};
use crate::{BakeCtx, Result, Scratch, Unit, compute_unit, unit_key};

// Pure: writes the item's outputs for every zoom; done = its outputs exist. One zoom at a time, so an
// item holds one ItemWriter's files open, whatever its zoom span.
pub fn bake_item(ctx: &BakeCtx, item: ItemId) -> Result<Counters> {
    let mut walk = Walk {
        ctx,
        item,
        bound: bake_bound(&ctx.opts, &ctx.store),
        active: (item.start_zoom..=item.end_zoom)
            .map(|z| Active::new(&ctx.rules, &ctx.store, z))
            .collect(),
        scratch: Scratch::default(),
        bytes: Vec::new(),
        spans: Vec::new(),
        counters: Counters::new(),
    };
    for z in item.start_zoom..=item.end_zoom {
        let mut writer = ItemWriter::create(&ctx.work, item, z)?;
        walk.descend(&mut writer, item.node, z)?;
        writer.finish()?;
    }
    Ok(walk.counters)
}

// Whether every zoom of the item has its outputs.
pub(crate) fn is_done(work: &Path, item: ItemId) -> bool {
    (item.start_zoom..=item.end_zoom).all(|z| ItemWriter::is_done(work, item, z))
}

pub(crate) fn merge_counters(into: &mut Counters, from: &Counters) {
    for (name, n) in from {
        *into.entry(name).or_default() += n;
    }
}

struct Span {
    layer: u16,
    key: Option<[u8; 16]>,
    range: Range<usize>,
}

struct Walk<'a> {
    ctx: &'a BakeCtx,
    item: ItemId,
    bound: Option<WorldRect>,
    // By zoom - start_zoom.
    active: Vec<Active<'a>>,
    scratch: Scratch,
    // The encoded units of the tile in hand, laid end to end; `spans` says whose.
    bytes: Vec<u8>,
    spans: Vec<Span>,
    counters: Counters,
}

impl Walk<'_> {
    // A node with no pieces in it and its margin at zoom `z` is one run; the rest descend, so work
    // follows the boundary.
    fn descend(&mut self, out: &mut ItemWriter, node: Node, z: u8) -> Result<()> {
        let whole = match self.bound {
            None => true,
            Some(bound) => {
                if !overlaps(node.rect(), bound) {
                    return Ok(());
                }
                contains(bound, node.rect())
            }
        };
        let active = &self.active[usize::from(z - self.item.start_zoom)];
        if node.z == z || (whole && !active.busy(&self.ctx.store, node)) {
            return self.emit(out, node, z);
        }
        for child in node.children() {
            self.descend(out, child, z)?;
        }
        Ok(())
    }

    // The unit bytes of the first tile under `node` at zoom `z`, written as a run over all of them.
    fn emit(&mut self, out: &mut ItemWriter, node: Node, z: u8) -> Result<()> {
        let first = Node::from_hilbert(z, node.hilbert() << (2 * u32::from(z - node.z)));
        self.units(first);
        let units: Vec<UnitBytes> = self
            .spans
            .iter()
            .map(|s| UnitBytes {
                layer: s.layer,
                key: s.key,
                bytes: &self.bytes[s.range.clone()],
            })
            .collect();
        if !units.is_empty() {
            out.push_run(node, z, &units)?;
        }
        Ok(())
    }

    // Fills `bytes` and `spans` with the tile's non-empty units in layer order: copied from the cache
    // on an equal key, else computed and encoded.
    fn units(&mut self, tile: Node) {
        let Walk {
            ctx,
            item,
            active,
            scratch,
            bytes,
            spans,
            counters,
            ..
        } = self;
        bytes.clear();
        spans.clear();
        let active = &active[usize::from(tile.z - item.start_zoom)];
        for &(layer, rule) in &active.layers {
            let key = || unit_key(&ctx.build, &ctx.store, rule, tile);
            let looked = ctx.cache.is_some().then(key);
            let start = bytes.len();
            let hit = looked.and_then(|k| {
                let name = ctx.rules.layer_name(usize::from(layer));
                let (old, old_bytes) = ctx.cache.as_ref()?.unit(tile.tile_id(), name)?;
                (*old == k).then_some(old_bytes)
            });
            if let Some(old) = hit {
                bytes.extend_from_slice(old);
                spans.push(Span {
                    layer,
                    key: looked,
                    range: start..bytes.len(),
                });
                *counters.entry("units.cached").or_default() += 1;
                continue;
            }
            let (unit, unit_counters) = compute_unit(&ctx.store, rule, tile, scratch);
            merge_counters(counters, &unit_counters);
            let (cols, key, name) = match unit {
                Unit::Empty => {
                    *counters.entry("units.empty").or_default() += 1;
                    continue;
                }
                Unit::Fill(cols) => (cols, None, "units.fill"),
                Unit::Data(cols) => (cols, Some(looked.unwrap_or_else(key)), "units.computed"),
            };
            encode_layer(&cols, bytes);
            spans.push(Span {
                layer,
                key,
                range: start..bytes.len(),
            });
            *counters.entry(name).or_default() += 1;
        }
    }
}
