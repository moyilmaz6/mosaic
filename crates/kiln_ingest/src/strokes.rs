// Line records joined into strokes per z8 join cell, simplified, cut into z13 pieces, in Hilbert order.

use std::ops::Range;

use kiln_core::{Counter, Counts, DatasetId, Pos, thread_cpu_s};
use kiln_math as math;
use kiln_settings::AttrKind;
use kiln_store::StoreBuilder;
use rayon::prelude::*;

use crate::centre::{self, Matched, NO_TAG, Tally};
use crate::chunk::{Chunk, ClassDict, FeatDesc, LineChunk, Way};
use crate::map::{self};
use crate::plan::LineDataset;
use crate::rejoin::CutEnd;
use crate::tuple::Interner;
use crate::write::{self, Classes};
use crate::{Clock, IngestCtx, IngestError, Result, Shard, Stage, check};

mod assembly;
mod prepare;
mod walk;

pub(crate) use assembly::{Assembly, EARTH_RADIUS_M, stroke_key};
use assembly::{Shaping, Sink};
pub(crate) use prepare::{CellTuples, on_border, weighted_lengths};
use prepare::{PrepBlock, PrepScratch, cell_tuples, number_cells, prepare, put_int};
pub(crate) use walk::{Walked, cut_ends, pair_group, straightness};
use walk::{pair_ends, walk};

pub(crate) const NONE: u32 = u32::MAX;
// Fixed sizes, so the store does not depend on the thread count.
const PREP: usize = 1024;
const BATCH: usize = 1024;
const SLICE: usize = 8192;

// Peak bytes a line shard in flight holds per input vertex of its join cells.
pub(crate) const BYTES_PER_VERTEX: u64 = 140;
// Bytes an input vertex counts toward `shard_bytes` when line shards are cut.
const LINE_SHARD_BYTES_PER_VERTEX: u64 = 16;

// Whole join cells: their range, input vertices and the row groups (group numbering) with lines in them.
pub(crate) struct LineShard {
    pub name: String,
    pub joins: Range<u32>,
    pub vertices: u64,
    pub rgs: Vec<usize>,
}

// Cut once their input vertices reach `shard_bytes`.
pub(crate) fn cut(hists: &[&[(u32, u64)]], shard_bytes: u64) -> Vec<LineShard> {
    let mut all: Vec<(u32, u64)> = hists.iter().flat_map(|h| h.iter().copied()).collect();
    all.sort_unstable_by_key(|c| c.0);
    let mut cells: Vec<(u32, u64)> = Vec::new();
    for (join, v) in all {
        match cells.last_mut() {
            Some(c) if c.0 == join => c.1 += v,
            _ => cells.push((join, v)),
        }
    }
    let mut shards = Vec::new();
    let (mut first, mut vertices) = (0usize, 0u64);
    for (k, &(join, v)) in cells.iter().enumerate() {
        vertices += v;
        if vertices * LINE_SHARD_BYTES_PER_VERTEX >= shard_bytes || k + 1 == cells.len() {
            let joins = cells[first].0..join + 1;
            let rgs = (0..hists.len())
                .filter(|&r| {
                    let h = hists[r];
                    let at = h.partition_point(|c| c.0 < joins.start);
                    h.get(at).is_some_and(|c| c.0 < joins.end)
                })
                .collect();
            shards.push(LineShard {
                name: format!("{:05}", joins.start),
                joins,
                vertices,
                rgs,
            });
            (first, vertices) = (k + 1, 0);
        }
    }
    shards
}

// A row group's (join cell, vertices) of its lines, sorted by join cell.
pub(crate) fn histogram(lc: &LineChunk) -> Vec<(u32, u64)> {
    let mut h: Vec<(u32, u64)> = (0..lc.lines.len())
        .map(|i| (lc.lines[i].join, lc.xy(i).len() as u64))
        .collect();
    h.sort_unstable_by_key(|c| c.0);
    let mut out: Vec<(u32, u64)> = Vec::new();
    for (join, v) in h {
        match out.last_mut() {
            Some(c) if c.0 == join => c.1 += v,
            _ => out.push((join, v)),
        }
    }
    out
}

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
struct LineKey {
    join: u32,
    id_hi: u64,
    id_lo: u64,
    part: u32,
    piece: u32,
    chunk: u32,
    index: u32,
}

pub(crate) struct Ctx<'a> {
    chunks: &'a [LineChunk],
    keys: &'a [LineKey],
    blocks: &'a [PrepBlock],
    // The join cell level: ends on its cell borders are border ends.
    pub level: u8,
}

impl Ctx<'_> {
    #[inline]
    pub(crate) fn class(&self, entry: u32) -> u16 {
        let (block, j) = self.prep((entry >> 1) as usize);
        block.lines[j].class
    }

    // Travel along the entry as matching sees it: 1 with it, -1 against, 0 either way or on a ramp.
    #[inline]
    pub(crate) fn way(&self, entry: u32) -> (Way, i8) {
        let k = &self.keys[(entry >> 1) as usize];
        let lc = &self.chunks[k.chunk as usize];
        let way = lc.ways[lc.lines[k.index as usize].row as usize];
        let travel = match (way.link, entry & 1) {
            (0, 1) => way.oneway,
            (0, _) => -way.oneway,
            _ => 0,
        };
        (way, travel)
    }

    // The route ref hashes of a chain entry's line, sorted.
    #[inline]
    pub(crate) fn refs(&self, entry: u32) -> &[u64] {
        let k = &self.keys[(entry >> 1) as usize];
        let lc = &self.chunks[k.chunk as usize];
        let way = &lc.ways[lc.lines[k.index as usize].row as usize];
        &lc.refs[way.refs as usize..way.refs as usize + usize::from(way.n_refs)]
    }

    #[inline]
    pub(crate) fn line_key(&self, entry: u32) -> (u64, u64, u32, u32) {
        let k = &self.keys[(entry >> 1) as usize];
        (k.id_hi, k.id_lo, k.part, k.piece)
    }

    #[inline]
    fn xy(&self, l: usize) -> &[Pos] {
        let k = &self.keys[l];
        self.chunks[k.chunk as usize].xy(k.index as usize)
    }

    #[inline]
    fn prep(&self, l: usize) -> (&PrepBlock, usize) {
        (&self.blocks[l / PREP], l % PREP)
    }

    #[inline]
    fn end(&self, e: u32) -> Pos {
        let xy = self.xy((e / 2) as usize);
        if e.is_multiple_of(2) {
            xy[0]
        } else {
            xy[xy.len() - 1]
        }
    }
}

pub(crate) struct Written {
    pub shards: Vec<(DatasetId, Shard)>,
    pub tally: Option<Tally>,
    pub cut_ends: Vec<(DatasetId, Vec<CutEnd>)>,
}

pub(crate) fn run(
    ctx: &IngestCtx,
    ds: &LineDataset,
    chunks: Vec<LineChunk>,
    joins: Range<u32>,
    name: &str,
    builder: &StoreBuilder,
    clock: &Clock,
) -> Result<Written> {
    let limits = &ctx.opts.settings.limits;
    if limits.stroke_join_level > 8 {
        return Err(IngestError::Data(
            "stroke_join_level above 8 does not fit the 16-bit join cell of an end key".into(),
        ));
    }
    let fields = ds.fields();
    let ranged: Vec<AttrKind> = ds.ranged.iter().map(|a| a.kind).collect();
    let mut counts = Counts::default();
    let timed = |cpu: f64| clock.cpu(ds.ds.id, Stage::Strokes, thread_cpu_s() - cpu);

    let classes = Classes::of(chunks.iter().map(|c| &c.classes))?;
    let mut dict = ClassDict::default();
    for key in classes.keys() {
        dict.code(key);
    }

    let (lo, hi) = (joins.start, joins.end);
    let mut keys: Vec<LineKey> = chunks
        .par_iter()
        .enumerate()
        .flat_map_iter(|(c, lc)| {
            (0u32..)
                .zip(&lc.lines)
                .filter(move |(_, l)| lo <= l.join && l.join < hi)
                .map(move |(i, l)| LineKey {
                    join: l.join,
                    id_hi: l.id[1],
                    id_lo: l.id[0],
                    part: l.source_part,
                    piece: lc.piece(i as usize),
                    chunk: c as u32,
                    index: i,
                })
        })
        .collect();
    keys.par_sort_unstable();
    let before = keys.len();
    keys.dedup_by_key(|k| (k.join, k.id_hi, k.id_lo, k.part, k.piece));
    counts[Counter::LinesDuplicates] = (before - keys.len()) as u64;
    let cells: Vec<Range<usize>> = {
        let mut cells = Vec::new();
        let mut start = 0;
        for (i, w) in keys.windows(2).enumerate() {
            if w[0].join != w[1].join {
                cells.push(start..i + 1);
                start = i + 1;
            }
        }
        if !keys.is_empty() {
            cells.push(start..keys.len());
        }
        cells
    };

    let level = limits.stroke_join_level;
    let mut ends = vec![0u128; 2 * keys.len()];
    let blocks: Vec<PrepBlock> = keys
        .par_chunks(PREP)
        .zip(ends.par_chunks_mut(2 * PREP))
        .enumerate()
        .map_init(PrepScratch::default, |s, (b, (keys, ends))| {
            let cpu = thread_cpu_s();
            let mut block = PrepBlock::default();
            let mut table = Interner::default();
            for (j, (k, e)) in keys.iter().zip(ends.chunks_mut(2)).enumerate() {
                let lc = &chunks[k.chunk as usize];
                let class = classes.code(k.chunk as usize, lc.lines[k.index as usize].class);
                prepare(
                    lc,
                    k.index as usize,
                    &ranged,
                    class,
                    s,
                    &mut block,
                    &mut table,
                );
                let xy = lc.xy(k.index as usize);
                let l = (b * PREP + j) as u32;
                for (end, p) in [xy[0], xy[xy.len() - 1]].into_iter().enumerate() {
                    let n = u128::from(2 * l + end as u32);
                    e[end] = if on_border(p, level) {
                        u128::from(k.join) << 112
                            | 0xFFFF << 96
                            | u128::from(u32::MAX) << 64
                            | n << 32
                            | n
                    } else {
                        u128::from(k.join) << 112
                            | u128::from(class) << 96
                            | u128::from(p[0]) << 64
                            | u128::from(p[1]) << 32
                            | n
                    };
                }
            }
            block.table = table.into_table();
            timed(cpu);
            block
        })
        .collect();
    counts[Counter::LineBoundaries] = blocks.iter().map(|b| b.ins.len() as u64).sum();
    ends.par_sort_unstable();

    let cos_limit = math::cos(limits.stroke_max_deflection_deg.to_radians());
    let c = Ctx {
        chunks: &chunks,
        keys: &keys,
        blocks: &blocks,
        level,
    };
    let rule = map::keep_rule(limits, ds.ds.simplify);
    let rules = ds
        .centre
        .as_ref()
        .map(|plan| centre::Rules::new(&plan.settings, &dict, rule));
    let per_cell: Vec<(Walked, CellTuples, Option<Matched>)> = cells
        .par_iter()
        .map(|cell| {
            let (w, ct) = rayon::join(
                || {
                    let ends = &ends[2 * cell.start..2 * cell.end];
                    let partner = pair_ends(&c, ends, cell.start as u32, cos_limit, &timed);
                    walk(&c, cell.start as u32, &partner, &timed)
                },
                || {
                    let blocks = cell.start / PREP..(cell.end - 1) / PREP + 1;
                    cell_tuples(&c.blocks[blocks.clone()], blocks.start, &timed)
                },
            );
            let matched = rules.as_ref().map(|rules| {
                let cpu = thread_cpu_s();
                let join = (limits.stroke_join_level, keys[cell.start].join);
                let m = centre::match_cell(&c, &w, &ct, rules, join);
                timed(cpu);
                m
            });
            (w, ct, matched)
        })
        .collect();
    drop(ends);

    let units = batches(per_cell.iter().map(|(w, ..)| w.strokes()));
    let tagged = rules.is_some();
    let class_hashes: Vec<u64> = classes.keys().map(check::class_hash).collect();
    let border_end = |f: &FeatDesc, row: usize, e: CutEnd| CutEnd {
        class: class_hashes[usize::from(f.class)],
        row: row as u32,
        length_m: f.fact,
        id: f.id,
        tiebreak: f.tiebreak,
        ..e
    };
    let (mut out, ends): (Vec<_>, Vec<_>) = units
        .par_iter()
        .map_init(Assembly::default, |a, (cell, strokes)| {
            let cpu = thread_cpu_s();
            let (w, ct, matched) = &per_cell[*cell];
            let mut chunk = Chunk::new(&[], strokes.len(), 0);
            chunk.classes = dict.clone();
            let mut tags = Vec::new();
            let mut ends = Vec::new();
            for st in strokes.clone() {
                let splits = matched.as_ref().map_or(&[][..], |m| m.splits(st as u32));
                let chain = w.chain(st);
                let tags = tagged.then_some(&mut tags);
                let sink = Sink {
                    chunk: &mut chunk,
                    tags,
                };
                a.stroke(&c, ct, chain, splits, Shaping { limits, rule }, sink)?;
                let row = chunk.features.len() - 1;
                let f = &chunk.features[row];
                ends.extend(
                    cut_ends(&c, chain)
                        .into_iter()
                        .flatten()
                        .map(|e| border_end(f, row, e)),
                );
            }
            chunk.counts[Counter::ChunkBytes] = chunk.bytes();
            timed(cpu);
            Ok(((chunk, tags), ends))
        })
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .unzip();
    let centre_units = batches(
        per_cell
            .iter()
            .map(|(.., m)| m.as_ref().map_or(0, |m| m.centres.len())),
    );
    let (mut centre_out, centre_ends): (Vec<_>, Vec<_>) = centre_units
        .par_iter()
        .map_init(Assembly::default, |a, (cell, lines)| {
            let cpu = thread_cpu_s();
            let m = per_cell[*cell]
                .2
                .as_ref()
                .expect("a cell with centre lines matched");
            let mut chunk = Chunk::new(&[], lines.len(), 0);
            chunk.classes = dict.clone();
            let mut tags = Vec::new();
            let mut ends = Vec::new();
            for i in lines.clone() {
                let line = &m.centres[i];
                a.xy.clone_from(&line.xy);
                a.ranges.clone_from(&line.ranges);
                a.tags.clear();
                a.tags.resize(line.ranges.len(), i as u32);
                let sink = Sink {
                    chunk: &mut chunk,
                    tags: Some(&mut tags),
                };
                a.put(line.key, line.class, Shaping { limits, rule }, sink)?;
                let row = chunk.features.len() - 1;
                let f = &chunk.features[row];
                ends.extend(
                    line.cut_ends()
                        .into_iter()
                        .flatten()
                        .map(|e| border_end(f, row, e)),
                );
            }
            chunk.counts[Counter::ChunkBytes] = chunk.bytes();
            timed(cpu);
            Ok(((chunk, tags), ends))
        })
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .unzip();
    drop(blocks);
    drop(chunks);

    let base = ds.ds.attrs.len() + ds.ranged.len();
    let split = |tag: u32, out: &mut Vec<u8>| put_int(out, (tag != NO_TAG).then_some(tag));
    let distinct = number_cells(
        &mut out,
        &per_cell,
        |w, _| w.strokes(),
        &fields,
        base,
        &|_, t, o| split(t, o),
        &timed,
    );
    counts[Counter::TuplesDistinct] = distinct;
    let centre_fields: Vec<AttrKind> = fields.iter().copied().chain([AttrKind::Float]).collect();
    let centre_suffix = |cell: usize, tag: u32, out: &mut Vec<u8>| {
        let line = &per_cell[cell].2.as_ref().expect("matched").centres[tag as usize];
        put_int(out, Some(u32::from(line.zoom)));
        out.push(1);
        out.extend_from_slice(&line.gap_m.to_bits().to_le_bytes());
    };
    number_cells(
        &mut centre_out,
        &per_cell,
        |_, m| m.as_ref().map_or(0, |m| m.centres.len()),
        &centre_fields,
        base,
        &centre_suffix,
        &timed,
    );
    let tally = rules.as_ref().map(|_| {
        let mut tally = Tally::default();
        per_cell
            .iter()
            .filter_map(|(.., m)| m.as_ref())
            .for_each(|m| tally.add(&m.tally));
        tally
    });
    drop(per_cell);
    drop(keys);

    let write = |id: DatasetId,
                 fields: &[AttrKind],
                 out: Vec<(Chunk, Vec<u32>)>,
                 ends: Vec<Vec<CutEnd>>,
                 mut counts: Counts|
     -> Result<(Shard, Vec<CutEnd>)> {
        let chunks: Vec<Chunk> = out.into_iter().map(|(chunk, _)| chunk).collect();
        let want: Vec<[u32; 2]> = (0u32..)
            .zip(&ends)
            .flat_map(|(c, ends)| ends.iter().map(move |e| [c, e.row]))
            .collect();
        let w = clock.write(id, || {
            write::write_shard(
                builder,
                id,
                write::Columns {
                    attrs: &[],
                    tuples: fields,
                },
                name,
                &chunks,
                ctx.opts.verify,
                &want,
            )
        })?;
        counts += &w.counts;
        chunks.iter().for_each(|chunk| counts += &chunk.counts);
        let ends = ends
            .into_iter()
            .flatten()
            .zip(&w.rows)
            .filter(|&(_, &row)| row != write::DROPPED)
            .map(|(e, &row)| CutEnd { row, ..e })
            .collect();
        Ok(((counts, w.entry, w.check), ends))
    };
    let (line, line_ends) = write(ds.ds.id, &fields, out, ends, counts)?;
    let (mut shards, mut cut_ends) = (vec![(ds.ds.id, line)], vec![(ds.ds.id, line_ends)]);
    if let Some(plan) = &ds.centre {
        let (centre, ends) = write(
            plan.id,
            &centre_fields,
            centre_out,
            centre_ends,
            Counts::default(),
        )?;
        shards.push((plan.id, centre));
        cut_ends.push((plan.id, ends));
    }
    Ok(Written {
        shards,
        tally,
        cut_ends,
    })
}

fn batches(counts: impl Iterator<Item = usize>) -> Vec<(usize, Range<usize>)> {
    counts
        .enumerate()
        .flat_map(|(cell, n)| {
            (0..n)
                .step_by(BATCH)
                .map(move |s| (cell, s..(s + BATCH).min(n)))
        })
        .collect()
}
