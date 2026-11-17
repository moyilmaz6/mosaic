use std::ops::Range;
use std::path::Path;

use kiln_core::report::Counters;
use kiln_core::{ItemId, Node, WorldRect};
use kiln_mlt::encode_layer;
use kiln_pmtiles::{ItemWriter, UnitBytes};

use crate::plan::{Active, bake_bound, contains, overlaps};
use crate::{BakeCtx, Result, Scratch, Unit, compute_unit, unit_key};

// Pure: writes the item's outputs for every zoom; done = its outputs exist.
pub fn bake_item(ctx: &BakeCtx, item: ItemId) -> Result<Counters> {
    let zooms = item.start_zoom..=item.end_zoom;
    let mut walk = Walk {
        ctx,
        item,
        bound: bake_bound(&ctx.opts, &ctx.store),
        active: zooms
            .clone()
            .map(|z| Active::new(&ctx.rules, &ctx.store, z))
            .collect(),
        writers: zooms
            .clone()
            .map(|z| ItemWriter::create(&ctx.work, item, z))
            .collect::<Result<_, _>>()?,
        scratch: Scratch::default(),
        bytes: Vec::new(),
        spans: Vec::new(),
        counters: Counters::new(),
    };
    let pending = zooms.fold(0u32, |bits, z| bits | (1 << z));
    walk.descend(item.node, pending)?;
    for writer in walk.writers {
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
    writers: Vec<ItemWriter>,
    scratch: Scratch,
    // The encoded units of the tile in hand, laid end to end; `spans` says whose.
    bytes: Vec<u8>,
    spans: Vec<Span>,
    counters: Counters,
}

impl Walk<'_> {
    // `pending` has a bit per zoom still to produce under `node`. A zoom with no pieces in the node and
    // its margin is one run; the rest descend, so work follows the boundary.
    fn descend(&mut self, node: Node, mut pending: u32) -> Result<()> {
        let whole = match self.bound {
            None => true,
            Some(bound) => {
                if !overlaps(node.rect(), bound) {
                    return Ok(());
                }
                contains(bound, node.rect())
            }
        };
        let own = 1u32 << node.z;
        if whole && pending != own {
            for z in node.z.max(self.item.start_zoom)..=self.item.end_zoom {
                let active = &self.active[usize::from(z - self.item.start_zoom)];
                if pending & (1 << z) != 0 && !active.busy(&self.ctx.store, node) {
                    self.emit(node, z)?;
                    pending &= !(1 << z);
                }
            }
        }
        if pending & own != 0 {
            self.emit(node, node.z)?;
            pending &= !own;
        }
        if pending != 0 {
            for child in node.children() {
                self.descend(child, pending)?;
            }
        }
        Ok(())
    }

    // The unit bytes of the first tile under `node` at zoom `z`, written as a run over all of them.
    fn emit(&mut self, node: Node, z: u8) -> Result<()> {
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
            let writer = &mut self.writers[usize::from(z - self.item.start_zoom)];
            writer.push_run(node, z, &units)?;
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
