use kiln_core::{Counter, GersId, KeepZoom, Pos, tiebreak, unproject};
use kiln_geom::KeepRule;
use kiln_math as math;
use kiln_store::{PartRole, RangeRow};

use super::prepare::{CellTuples, Ins, delta, world};
use super::{Ctx, PREP};
use crate::centre::{NO_TAG, Split};
use crate::chunk::{Chunk, FeatDesc, PartDesc};
use crate::map::{self, Shaper};
use crate::{IngestError, Result};

pub(crate) const EARTH_RADIUS_M: f64 = 6_371_008.8;

// One worker's stroke buffers, reused across strokes.
#[derive(Default)]
pub(crate) struct Assembly {
    pub xy: Vec<Pos>,
    // (start in stroke numbering, cell tuple id).
    pub ranges: Vec<(u32, u32)>,
    // Where each chain entry's vertices start in `xy`.
    pub entries: Vec<u32>,
    // Per range, the tag `number` adds fields by: a split zoom on strokes, a centre line's index on centre lines.
    pub tags: Vec<u32>,
    cuts: Vec<u32>,
    starts: Vec<u32>,
    shaper: Shaper,
}

impl Assembly {
    // One stroke copied once into stroke order, its ranges coalesced.
    pub(crate) fn gather(&mut self, c: &Ctx, ct: &CellTuples, chain: &[u32]) {
        self.xy.clear();
        self.ranges.clear();
        self.entries.clear();
        let push = |ranges: &mut Vec<(u32, u32)>, start: usize, b: usize, k: usize| {
            let tuple = ct.id(b, c.blocks[b].tuples[k]);
            if ranges.last().is_none_or(|r| r.1 != tuple) {
                ranges.push((start as u32, tuple));
            }
        };
        for &entry in chain {
            let (l, forward) = ((entry >> 1) as usize, entry & 1 == 1);
            let (block, j) = c.prep(l);
            let b = l / PREP;
            let xy = c.xy(l);
            let ins = block.ins(j);
            let offset = self.xy.len().saturating_sub(1);
            self.entries.push(offset as u32);
            let skip = !self.xy.is_empty();
            let last = block.lines[j].n as usize - 1;
            let at = self.xy.len();
            emit(&mut self.xy, xy, ins, skip && forward, skip && !forward);
            let ranges = block.ranges(j);
            if forward {
                for k in ranges {
                    push(&mut self.ranges, offset + block.starts[k] as usize, b, k);
                }
            } else {
                self.xy[at..].reverse();
                let mut end = last;
                for k in ranges.rev() {
                    push(&mut self.ranges, offset + last - end, b, k);
                    end = block.starts[k] as usize;
                }
            }
        }
    }

    pub(super) fn stroke(
        &mut self,
        c: &Ctx,
        ct: &CellTuples,
        chain: &[u32],
        splits: &[Split],
        shaping: Shaping,
        sink: Sink,
    ) -> Result<()> {
        self.gather(c, ct, chain);
        self.split(splits);
        let key = stroke_key(c, chain);
        let class = c.class(chain[0]);
        self.put(key, class, shaping, sink)
    }

    fn split(&mut self, splits: &[Split]) {
        self.tags.clear();
        if splits.is_empty() {
            self.tags.resize(self.ranges.len(), NO_TAG);
            return;
        }
        self.cuts.clear();
        self.cuts.extend(self.ranges.iter().map(|r| r.0));
        self.cuts.extend(splits.iter().flat_map(|s| [s.from, s.to]));
        self.cuts.sort_unstable();
        self.cuts.dedup();
        let last = self.xy.len() as u32 - 1;
        let ranges = std::mem::take(&mut self.ranges);
        for &at in self.cuts.iter().filter(|&&at| at < last) {
            let tuple = ranges[ranges.partition_point(|r| r.0 <= at) - 1].1;
            let tag = splits
                .iter()
                .find(|s| s.from <= at && at < s.to)
                .map_or(NO_TAG, |s| u32::from(s.zoom));
            let same =
                self.ranges.last().map(|r| r.1) == Some(tuple) && self.tags.last() == Some(&tag);
            if !same {
                self.ranges.push((at, tuple));
                self.tags.push(tag);
            }
        }
    }

    // The line in `xy` with its ranges and tags, simplified and cut into `chunk` as one feature.
    pub(crate) fn put(
        &mut self,
        key: (u64, u64, u32, u32),
        class: u16,
        shaping: Shaping,
        sink: Sink,
    ) -> Result<()> {
        let Shaping { limits, rule } = shaping;
        let Sink { chunk, tags } = sink;
        let xy = &self.xy;
        let length_m = length_m(xy);
        let size: f64 = xy
            .windows(2)
            .map(|w| {
                let (dx, dy) = delta(world(w[0]), world(w[1]));
                (dx * dx + dy * dy).sqrt()
            })
            .sum();
        self.starts.clear();
        self.starts.extend(self.ranges.iter().map(|r| r.0));
        let local = chunk.features.len() as u32;
        let first_piece = chunk.pieces.len();
        let part = chunk.parts.len() as u32;
        let range = chunk.ranges.len() as u32;
        self.shaper
            .line(
                chunk,
                rule,
                xy,
                &mut self.starts,
                [local, 0, u32::from(class)],
            )
            .ok_or_else(|| {
                let id = GersId(u128::from(key.0) << 64 | u128::from(key.1));
                IngestError::Data(format!(
                    "stroke {id}: longer than u32::MAX along units (about 640,000 km)"
                ))
            })?;
        map::finish_pieces(chunk, first_piece);
        let pieces = (chunk.pieces.len() - first_piece) as u64;
        chunk.ranges.extend(
            self.starts
                .iter()
                .zip(&self.ranges)
                .map(|(&start, &(_, tuple))| RangeRow { start, tuple }),
        );
        if let Some(tags) = tags {
            tags.extend_from_slice(&self.tags);
        }
        chunk.parts.push(PartDesc {
            size,
            polygon: 0,
            keep: KeepZoom::from_length(size, limits.size_floor_px),
            role: PartRole::Line as u8,
            _0: 0,
        });
        chunk.features.push(FeatDesc {
            id: [key.1, key.0],
            tiebreak: tiebreak(xy[0]),
            fact: length_m,
            local,
            part,
            parts: 1,
            range,
            ranges: self.ranges.len() as u32,
            source_part: key.2,
            class,
            _0: 0,
            piece: key.3,
        });
        let counts = &mut chunk.counts;
        counts[Counter::Strokes] += 1;
        counts[Counter::Ranges] += self.ranges.len() as u64;
        counts[Counter::LineVerticesStored] += self.shaper.stored() as u64;
        counts[Counter::LinePieces] += pieces;
        counts[Counter::FeaturesMapped] += 1;
        counts[Counter::PartsMapped] += 1;
        Ok(())
    }
}

pub(crate) struct Shaping<'a> {
    pub limits: &'a kiln_settings::Limits,
    pub rule: KeepRule,
}

pub(crate) struct Sink<'a> {
    pub chunk: &'a mut Chunk,
    pub tags: Option<&'a mut Vec<u32>>,
}

pub(crate) fn stroke_key(c: &Ctx, chain: &[u32]) -> (u64, u64, u32, u32) {
    chain
        .iter()
        .map(|&e| c.line_key(e))
        .min()
        .expect("a chain has a line")
}

fn emit(out: &mut Vec<Pos>, xy: &[Pos], ins: &[Ins], drop_first: bool, drop_last: bool) {
    let mut k = 0;
    let n = xy.len();
    for (i, &v) in xy.iter().enumerate() {
        if !(i == 0 && drop_first || i + 1 == n && drop_last) {
            out.push(v);
        }
        while let Some(p) = ins.get(k).filter(|p| p.after as usize == i) {
            out.push(p.p);
            k += 1;
        }
    }
}

// Geodesic length on the sphere, by haversine; each vertex unprojected once.
fn length_m(xy: &[Pos]) -> f64 {
    let at = |p: Pos| {
        let (lon, lat) = unproject(world(p));
        let lat = lat.to_radians();
        (lon, lat, math::cos(lat))
    };
    let mut prev = at(xy[0]);
    xy[1..]
        .iter()
        .map(|&p| {
            let ((lon1, p1, c1), (lon2, p2, c2)) = (prev, at(p));
            prev = (lon2, p2, c2);
            let h = math::sin((p2 - p1) / 2.0).powi(2)
                + c1 * c2 * math::sin((lon2 - lon1).to_radians() / 2.0).powi(2);
            2.0 * EARTH_RADIUS_M * math::asin(h.sqrt().min(1.0))
        })
        .sum()
}
