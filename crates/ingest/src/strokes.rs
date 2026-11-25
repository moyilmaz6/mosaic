// Line datasets: the line records of one shard's join cells joined into strokes per z8 join cell, tuples interned per
// join cell, each stroke simplified once and cut into z13 pieces, written as one shard of whole join cells in Hilbert order.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::atomic::{AtomicU32, Ordering};

use kiln_core::{
    Counter, Counts, DatasetId, GRID_SHIFT, GRID_STEPS, KeepZoom, Pos, WorldXY, grid_point,
    thread_cpu_s, tiebreak, unproject,
};
use kiln_math as math;
use kiln_settings::AttrKind;
use kiln_store::{PartRole, RangeRow, StoreBuilder};
use rayon::prelude::*;

use crate::centre::{self, Matched, NO_TAG, Split, Tally};
use crate::chunk::{
    AttrColumn, Chunk, ClassDict, FeatDesc, LineChunk, PartDesc, RangedRec, Tuples, Way,
};
use crate::map::{self, Shaper};
use crate::plan::LineDataset;
use crate::rejoin::CutEnd;
use crate::tuple::{self, Interner, Table};
use crate::write::{self, Classes};
use crate::{Clock, IngestCtx, IngestError, Result, Shard, Stage, check};

pub(crate) const EARTH_RADIUS_M: f64 = 6_371_008.8;
pub(crate) const NONE: u32 = u32::MAX;
// Lines per prepared block, strokes per output chunk, ends per pairing or walking slice and tuple partitions per
// join cell: fixed, so the store does not depend on the thread count.
const PREP: usize = 1024;
const BATCH: usize = 1024;
const SLICE: usize = 8192;
const PARTS: usize = 16;

// Peak bytes a line shard in flight holds per input vertex of its join cells.
pub(crate) const BYTES_PER_VERTEX: u64 = 136;
// Bytes an input vertex counts toward `shard_bytes` when line shards are cut.
const LINE_SHARD_BYTES_PER_VERTEX: u64 = 16; // ph

// Whole join cells: their range, input vertices and the row groups (group numbering) with lines in them.
pub(crate) struct LineShard {
    pub name: String,
    pub joins: Range<u32>,
    pub vertices: u64,
    pub rgs: Vec<usize>,
}

// Join cells in order, cut once their input vertices reach `shard_bytes`, from each row group's sorted (join cell, vertices).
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

// A line record after dedupe, in (join cell, id, source part, piece) order: its index is the line's number.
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

// An inserted range boundary: after source vertex `after`.
#[derive(Clone, Copy)]
struct Ins {
    after: u32,
    p: Pos,
}

// A line prepared for strokes; ins_end and range_end close its entries in the block.
#[derive(Clone, Copy, Default)]
struct Prep {
    ins_end: u32,
    range_end: u32,
    // Vertices with the boundaries inserted.
    n: u32,
    class: u16,
    // From each end's vertex to its source neighbour: end 0 is the first vertex, end 1 the last.
    away: [[i32; 2]; 2],
}

// PREP consecutive lines prepared: inserted boundaries, and per range its start (line numbering) and its tuple in `table`.
#[derive(Default)]
struct PrepBlock {
    lines: Vec<Prep>,
    ins: Vec<Ins>,
    starts: Vec<u32>,
    tuples: Vec<u32>,
    table: Table,
}

impl PrepBlock {
    fn ins(&self, j: usize) -> &[Ins] {
        let start = if j == 0 { 0 } else { self.lines[j - 1].ins_end };
        &self.ins[start as usize..self.lines[j].ins_end as usize]
    }

    fn ranges(&self, j: usize) -> Range<usize> {
        let start = if j == 0 {
            0
        } else {
            self.lines[j - 1].range_end
        };
        start as usize..self.lines[j].range_end as usize
    }
}

#[derive(Clone, Copy)]
struct Extent {
    from: u32,
    to: u32,
    rec: u32,
    attr: u16,
    whole: bool,
}

#[derive(Default)]
struct PrepScratch {
    fractions: Vec<f64>,
    lengths: Vec<f64>,
    at: Vec<u32>,
    extents: Vec<Extent>,
    starts: Vec<u32>,
    items: Vec<[u32; 2]>,
    tuple: Vec<u8>,
}

// The tuples of one join cell: every tuple of the blocks its lines are in, interned by bytes in PARTS partitions by
// hash, and the cell id of each block tuple. Equal bytes have equal ids.
pub(crate) struct CellTuples {
    first_block: usize,
    // Per block from `first_block`: where its tuples start in `ids`.
    base: Vec<u32>,
    ids: Vec<u32>,
    // Ids of partition p start at starts[p].
    starts: Vec<u32>,
    parts: Vec<Table>,
}

impl CellTuples {
    #[inline]
    fn id(&self, block: usize, k: u32) -> u32 {
        self.ids[(self.base[block - self.first_block] + k) as usize]
    }

    fn len(&self) -> usize {
        self.starts[PARTS] as usize
    }

    pub(crate) fn get(&self, id: u32) -> &[u8] {
        let p = self.starts.partition_point(|&s| s <= id) - 1;
        self.parts[p].get((id - self.starts[p]) as usize)
    }
}

// The strokes of one join cell: chains as (line << 1 | forward) with bounds per stroke.
#[derive(Default)]
pub(crate) struct Walked {
    entries: Vec<u32>,
    bounds: Vec<u32>,
}

impl Walked {
    fn new() -> Walked {
        Walked {
            entries: Vec::new(),
            bounds: vec![0],
        }
    }

    pub(crate) fn strokes(&self) -> usize {
        self.bounds.len() - 1
    }

    pub(crate) fn chain(&self, stroke: usize) -> &[u32] {
        &self.entries[self.bounds[stroke] as usize..self.bounds[stroke + 1] as usize]
    }

    fn append(&mut self, other: &Walked) {
        let at = self.entries.len() as u32;
        self.entries.extend_from_slice(&other.entries);
        self.bounds.extend(other.bounds[1..].iter().map(|b| at + b));
    }
}

pub(crate) struct Ctx<'a> {
    chunks: &'a [LineChunk],
    keys: &'a [LineKey],
    blocks: &'a [PrepBlock],
    // The join cell level: ends on its cell borders are border ends.
    pub level: u8,
}

impl Ctx<'_> {
    // The class code of a chain entry's line.
    #[inline]
    pub(crate) fn class(&self, entry: u32) -> u16 {
        let (block, j) = self.prep((entry >> 1) as usize);
        block.lines[j].class
    }

    // The way of a chain entry's line, and its travel along the entry as matching sees it: 1 with it,
    // -1 against, 0 either way or on a ramp.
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

    // The id, source part and piece of a chain entry's line, as (high word, low word, part, piece).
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

// A line shard as written: the line dataset's shard, then with centre lines theirs, the matching's tally, and each
// dataset's stroke ends on join cell borders with their rows.
pub(crate) struct Written {
    pub shards: Vec<(DatasetId, Shard)>,
    pub tally: Option<Tally>,
    pub cut_ends: Vec<(DatasetId, Vec<CutEnd>)>,
}

// Joins, simplifies and writes the lines of join cells `joins` as shard `name`, from the row groups holding them, in order.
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
        return Err(IngestError::Source(
            "stroke_join_level above 8 does not fit the 16-bit join cell of an end key".into(),
        ));
    }
    let fields = ds.fields();
    let ranged: Vec<AttrKind> = ds.ranged.iter().map(|a| a.kind).collect();
    let mut counts = Counts::default();
    // CPU of one piece of work with no parallel work inside it.
    let timed = |cpu: f64| clock.cpu(ds.ds.id, Stage::Strokes, thread_cpu_s() - cpu);

    let classes = Classes::of(chunks.iter().map(|c| &c.classes))?;
    let mut dict = ClassDict::default();
    for key in classes.keys() {
        dict.code(key);
    }

    // Every record in `joins`, sorted once by (join cell, id, source part, piece); copies of one are dropped.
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

    // Lines prepared in blocks, each block's tuples interned once; each line's two end keys (join, class, x, y, end),
    // one sort for every cell. An end on a join cell border gets a node of its own: rejoin pairs it.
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

    // Per cell, its ends paired and its strokes walked, side by side with its tuples interned; then
    // with centre lines, the two sides of its divided roads matched.
    let cos_limit = math::cos(limits.stroke_max_deflection_deg.to_radians());
    let c = Ctx {
        chunks: &chunks,
        keys: &keys,
        blocks: &blocks,
        level,
    };
    let store = KeepZoom::threshold(limits.max_zoom, 1.0);
    let rules = ds
        .centre
        .as_ref()
        .map(|plan| centre::Rules::new(&plan.settings, &dict, limits, store));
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

    // Strokes in batches of BATCH per cell, each an output chunk; the cell's ranges are then numbered in order.
    // With each, the stroke ends on join cell borders, `row` its feature in the chunk.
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
                a.stroke(&c, ct, chain, splits, limits, store, &mut chunk, tags);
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
            ((chunk, tags), ends)
        })
        .unzip();
    // Centre lines likewise, each range tagged with its line's index in the cell.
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
                a.put(
                    line.key,
                    line.class,
                    limits,
                    store,
                    &mut chunk,
                    Some(&mut tags),
                );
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
            ((chunk, tags), ends)
        })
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

    // Written, with the border ends' feature rows; ends of dropped copies go, the kept copy carries them.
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
                &[],
                fields,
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

// (cell, range of items) per cell in batches of BATCH, from each cell's item count.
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

// An Int tuple field: null, or a value.
fn put_int(out: &mut Vec<u8>, v: Option<u32>) {
    match v {
        None => out.push(0),
        Some(v) => {
            out.push(1);
            out.extend_from_slice(&i64::from(v).to_le_bytes());
        }
    }
}

// Each cell's output chunks numbered, from the cell's item count (`items`, batched as `batches` does).
fn number_cells(
    out: &mut [(Chunk, Vec<u32>)],
    per_cell: &[(Walked, CellTuples, Option<Matched>)],
    items: impl Fn(&Walked, &Option<Matched>) -> usize,
    fields: &[AttrKind],
    base: usize,
    suffix: &(dyn Fn(usize, u32, &mut Vec<u8>) + Sync),
    timed: &(impl Fn(f64) + Sync),
) -> u64 {
    let mut cell_chunks = Vec::with_capacity(per_cell.len());
    let mut rest = out;
    for (cell, (w, ct, m)) in per_cell.iter().enumerate() {
        let (head, tail) = rest.split_at_mut(items(w, m).div_ceil(BATCH));
        cell_chunks.push((cell, head, ct));
        rest = tail;
    }
    cell_chunks
        .into_par_iter()
        .map(|(cell, chunks, ct)| {
            number(chunks, ct, fields, base, &|t, o| suffix(cell, t, o), timed)
        })
        .sum()
}

// Every tuple of the cell's blocks interned by bytes; partition p takes the tuples whose hash starts with p, in
// block order, so ids do not depend on the thread count.
fn cell_tuples(
    blocks: &[PrepBlock],
    first_block: usize,
    timed: &(impl Fn(f64) + Sync),
) -> CellTuples {
    let mut base = Vec::with_capacity(blocks.len());
    let mut n = 0u32;
    for b in blocks {
        base.push(n);
        n += b.table.len() as u32;
    }
    let shift = 64 - PARTS.trailing_zeros();
    let parts: Vec<(Table, Vec<[u32; 2]>)> = (0..PARTS)
        .into_par_iter()
        .map(|p| {
            let cpu = thread_cpu_s();
            let mut table = Interner::default();
            let mut placed = Vec::new();
            for (block, &at) in blocks.iter().zip(&base) {
                let t = &block.table;
                for k in 0..t.len() {
                    let h = t.hash(k);
                    if (h >> shift) as usize == p {
                        placed.push([at + k as u32, table.intern_hashed(t.get(k), h)]);
                    }
                }
            }
            timed(cpu);
            (table.into_table(), placed)
        })
        .collect();
    let mut starts = Vec::with_capacity(PARTS + 1);
    let mut total = 0u32;
    for (t, _) in &parts {
        starts.push(total);
        total += t.len() as u32;
    }
    starts.push(total);
    let mut ids = vec![0u32; n as usize];
    for ((_, placed), &start) in parts.iter().zip(&starts) {
        for &[at, id] in placed {
            ids[at as usize] = start + id;
        }
    }
    CellTuples {
        first_block,
        base,
        ids,
        starts,
        parts: parts.into_iter().map(|(t, _)| t).collect(),
    }
}

// The cell's ranges get tuple rows in order of first use, past `base` fields one per distinct (tuple, tag) with the
// fields after `base` written by `suffix` from the tag; the cell's first chunk holds the tuple table.
fn number(
    cell: &mut [(Chunk, Vec<u32>)],
    ct: &CellTuples,
    fields: &[AttrKind],
    base: usize,
    suffix: &(dyn Fn(u32, &mut Vec<u8>) + Sync),
    timed: &(impl Fn(f64) + Sync),
) -> u64 {
    let cpu = thread_cpu_s();
    let mut order: Vec<(u32, u32)> = Vec::new();
    if base == fields.len() {
        let mut row = vec![NONE; ct.len()];
        for (chunk, _) in cell.iter_mut() {
            for r in &mut chunk.ranges {
                let k = &mut row[r.tuple as usize];
                if *k == NONE {
                    *k = order.len() as u32;
                    order.push((r.tuple, NO_TAG));
                }
                r.tuple = *k;
            }
        }
    } else {
        let mut row: HashMap<(u32, u32), u32> = HashMap::new();
        for (chunk, tags) in cell.iter_mut() {
            for (r, &tag) in chunk.ranges.iter_mut().zip(tags.iter()) {
                let next = order.len() as u32;
                let k = *row.entry((r.tuple, tag)).or_insert_with(|| {
                    order.push((r.tuple, tag));
                    next
                });
                r.tuple = k;
            }
        }
    }
    let mut columns: Vec<AttrColumn> = fields.iter().map(|&k| AttrColumn::new(k, 0)).collect();
    let mut extra = Vec::new();
    for (i, &(id, tag)) in order.iter().enumerate() {
        let mut b = ct.get(id);
        for (col, &kind) in columns[..base].iter_mut().zip(fields) {
            tuple::push_field(col, kind, i, &mut b);
        }
        if base < fields.len() {
            extra.clear();
            suffix(tag, &mut extra);
            let mut b = &extra[..];
            for (col, &kind) in columns[base..].iter_mut().zip(&fields[base..]) {
                tuple::push_field(col, kind, i, &mut b);
            }
        }
    }
    let len = order.len() as u32;
    if let Some((first, _)) = cell.first_mut() {
        first.tuples = Some(Tuples { columns, len });
        first.counts[Counter::ChunkBytes] = first.bytes();
    }
    timed(cpu);
    u64::from(len)
}

// A range value's extent as fractions of the line, when it has a finite `between`.
fn span(r: &RangedRec) -> Option<[f64; 2]> {
    let [a, b] = r.between;
    (r.whole == 0 && a.is_finite() && b.is_finite())
        .then(|| [a.min(b).clamp(0.0, 1.0), a.max(b).clamp(0.0, 1.0)])
}

// One line: its range boundaries inserted, its ranges (equal neighbours coalesced) with their tuples interned in the
// block's table, its ends.
fn prepare(
    lc: &LineChunk,
    i: usize,
    ranged: &[AttrKind],
    class: u16,
    s: &mut PrepScratch,
    out: &mut PrepBlock,
    table: &mut Interner,
) {
    let rec = &lc.lines[i];
    let xy = lc.xy(i);
    let values = lc.ranged(rec.row);
    // A piece's extents as fractions of the piece: (f - w0) / (w1 - w0), clamped.
    let [w0, w1] = lc.window(i);
    let remap = |e: [f64; 2]| e.map(|f| ((f - w0) / (w1 - w0)).clamp(0.0, 1.0));
    s.fractions.clear();
    for f in values.iter().filter_map(span).flat_map(remap) {
        if f > 0.0 && f < 1.0 {
            s.fractions.push(f);
        }
    }
    if s.fractions.len() > 1 {
        s.fractions.sort_unstable_by(f64::total_cmp);
        s.fractions.dedup();
    }
    let n = insert_boundaries(xy, s, &mut out.ins);
    let last = n as u32 - 1;
    let PrepScratch {
        fractions,
        at,
        extents,
        starts,
        items,
        tuple: bytes,
        ..
    } = s;
    let position = |f: f64| match f {
        f if f <= 0.0 => 0,
        f if f >= 1.0 => last,
        f => at[fractions.partition_point(|g| *g < f)],
    };
    extents.clear();
    for (k, r) in (0u32..).zip(values) {
        let [a, b] = span(r).unwrap_or([0.0, 1.0]);
        let whole = a <= 0.0 && b >= 1.0;
        let [a, b] = remap([a, b]);
        extents.push(Extent {
            from: position(a),
            to: position(b),
            rec: k,
            attr: r.attr,
            whole,
        });
    }
    starts.clear();
    starts.push(0);
    starts.extend(
        extents
            .iter()
            .flat_map(|e| [e.from, e.to])
            .filter(|&p| p < last),
    );
    starts.sort_unstable();
    starts.dedup();
    let head = lc.head(rec.row);
    let first_range = out.starts.len();
    for (k, &from) in starts.iter().enumerate() {
        let to = starts.get(k + 1).copied().unwrap_or(last);
        bytes.clear();
        bytes.extend_from_slice(head);
        for (a, &kind) in (0u16..).zip(ranged) {
            let mut covering = extents
                .iter()
                .filter(|e| e.attr == a && e.from <= from && to <= e.to);
            let value = |e: &Extent| lc.value(&values[e.rec as usize]);
            if kind == AttrKind::Flags {
                // The flags in effect on the stretch, whole-line and part-of-line alike.
                items.clear();
                for e in covering {
                    let r = &values[e.rec as usize];
                    let mut b = value(e);
                    for _ in 0..tuple::take_u32(&mut b) {
                        let item = tuple::take_str(&mut b);
                        let off = r.value as usize + (lc.value(r).len() - b.len() - item.len());
                        items.push([off as u32, item.len() as u32]);
                    }
                }
                let item = |[o, n]: [u32; 2]| &lc.values[o as usize..(o + n) as usize];
                items.sort_unstable_by(|x, y| item(*x).cmp(item(*y)));
                items.dedup_by(|x, y| item(*x) == item(*y));
                if items.is_empty() {
                    bytes.push(0);
                } else {
                    bytes.push(1);
                    bytes.extend_from_slice(&(items.len() as u32).to_le_bytes());
                    for &it in items.iter() {
                        tuple::put_str(bytes, item(it));
                    }
                }
            } else {
                let first = covering.next();
                let chosen = first
                    .filter(|e| !e.whole)
                    .or_else(|| covering.find(|e| !e.whole))
                    .or(first);
                match chosen {
                    Some(e) => {
                        bytes.push(1);
                        bytes.extend_from_slice(value(e));
                    }
                    None => bytes.push(0),
                }
            }
        }
        let id = table.intern(bytes);
        if out.tuples.len() == first_range || out.tuples.last() != Some(&id) {
            out.starts.push(from);
            out.tuples.push(id);
        }
    }
    let m = xy.len();
    let away = |a: Pos, b: Pos| [b[0] as i32 - a[0] as i32, b[1] as i32 - a[1] as i32];
    out.lines.push(Prep {
        ins_end: out.ins.len() as u32,
        range_end: out.starts.len() as u32,
        n: n as u32,
        class,
        away: [away(xy[0], xy[1]), away(xy[m - 1], xy[m - 2])],
    });
}

#[inline]
fn world(p: Pos) -> WorldXY {
    WorldXY::from(p)
}

fn delta(a: WorldXY, b: WorldXY) -> (f64, f64) {
    (b.x as f64 - a.x as f64, f64::from(b.y) - f64::from(a.y))
}

// The cos-latitude-scaled length of each segment: the measure range fractions are placed by.
pub(crate) fn weighted_lengths(xy: &[Pos], out: &mut Vec<f64>) {
    out.clear();
    out.extend(xy.windows(2).map(|w| {
        let (a, b) = (world(w[0]), world(w[1]));
        let (dx, dy) = delta(a, b);
        let mid = WorldXY {
            x: a.x,
            y: ((u64::from(a.y) + u64::from(b.y)) / 2) as u32,
        };
        (dx * dx + dy * dy).sqrt() * math::cos(unproject(mid).1.to_radians())
    }));
}

// Whether a point lies on a border of the `level` cells.
pub(crate) fn on_border(p: Pos, level: u8) -> bool {
    let side = GRID_STEPS >> level;
    p[0].is_multiple_of(side) || p[1].is_multiple_of(side)
}

// A vertex at each fraction (cos-latitude-scaled length, on the grid) into `ins`, and in `s.at` the vertex position
// of each fraction; a boundary on an existing vertex or on an earlier boundary uses it. Returns the vertex count.
fn insert_boundaries(xy: &[Pos], s: &mut PrepScratch, ins: &mut Vec<Ins>) -> usize {
    s.at.clear();
    if s.fractions.is_empty() {
        return xy.len();
    }
    weighted_lengths(xy, &mut s.lengths);
    let total: f64 = s.lengths.iter().sum();
    let mut next = 0;
    let (mut from, mut len) = (0.0, 0u32);
    for (i, &seg) in s.lengths.iter().enumerate() {
        let (a, b) = (xy[i], xy[i + 1]);
        len += 1;
        let mut last = a;
        let to = from + seg;
        let last_segment = i + 2 == xy.len();
        while let Some(&f) = s.fractions.get(next) {
            let t = f * total;
            if t > to && !last_segment {
                break;
            }
            next += 1;
            let r = ((t - from) / seg).clamp(0.0, 1.0);
            let (wa, (dx, dy)) = (world(a), delta(world(a), world(b)));
            let g = grid_point(wa.x as f64 + r * dx, f64::from(wa.y) + r * dy);
            let p = [(g.x >> GRID_SHIFT) as u32, g.y >> GRID_SHIFT];
            if p == b {
                s.at.push(len);
            } else {
                if p != last {
                    ins.push(Ins { after: i as u32, p });
                    len += 1;
                    last = p;
                }
                s.at.push(len - 1);
            }
        }
        from = to;
    }
    len as usize + 1
}

// For each end of the cell's lines (2 per line, numbered from the cell's first line) its partner end, or NONE.
// Ends of one class at one point pair: two join; more pair greedily by straightest continuation under the limit, ties by id.
fn pair_ends(
    c: &Ctx,
    ends: &[u128],
    first: u32,
    cos_limit: f64,
    timed: &(impl Fn(f64) + Sync),
) -> Vec<u32> {
    let node = |k: u128| k >> 32;
    let local = |k: u128| (k as u32) - 2 * first;
    // Slices of about SLICE ends, cut between groups.
    let mut cuts = vec![0];
    while let Some(&at) = cuts.last().filter(|&&at| at < ends.len()) {
        let mut e = (at + SLICE).min(ends.len());
        while e < ends.len() && node(ends[e - 1]) == node(ends[e]) {
            e += 1;
        }
        cuts.push(e);
    }
    let partner: Vec<AtomicU32> = (0..ends.len()).map(|_| AtomicU32::new(NONE)).collect();
    let set = |a: u32, b: u32| {
        partner[a as usize].store(b, Ordering::Relaxed);
        partner[b as usize].store(a, Ordering::Relaxed);
    };
    let away = |e: u128| {
        let e = e as u32;
        let (block, j) = c.prep((e / 2) as usize);
        block.lines[j].away[(e % 2) as usize]
    };
    cuts.par_windows(2).for_each_init(
        || (Vec::new(), Vec::new()),
        |(pairs, mate), w| {
            let cpu = thread_cpu_s();
            for group in ends[w[0]..w[1]].chunk_by(|&a, &b| node(a) == node(b)) {
                let cos = |i: usize, j: usize| straightness(away(group[i]), away(group[j]));
                pair_group(group.len(), cos, cos_limit, pairs, mate);
                for (i, &m) in mate.iter().enumerate() {
                    if m != NONE && i < m as usize {
                        set(local(group[i]), local(group[m as usize]));
                    }
                }
            }
            timed(cpu);
        },
    );
    partner.into_iter().map(AtomicU32::into_inner).collect()
}

// The partner of each of `n` ends at one point within the group, or NONE: two ends pair; more pair greedily by
// straightest continuation (`cos`) above the limit, ties by index.
pub(crate) fn pair_group(
    n: usize,
    cos: impl Fn(usize, usize) -> f64,
    cos_limit: f64,
    pairs: &mut Vec<(f64, usize, usize)>,
    mate: &mut Vec<u32>,
) {
    mate.clear();
    mate.resize(n, NONE);
    if n == 2 {
        mate.copy_from_slice(&[1, 0]);
        return;
    }
    pairs.clear();
    for i in 0..n {
        for j in i + 1..n {
            let c = cos(i, j);
            if c > cos_limit {
                pairs.push((c, i, j));
            }
        }
    }
    pairs.sort_by(|x, y| y.0.total_cmp(&x.0).then((x.1, x.2).cmp(&(y.1, y.2))));
    for &(_, i, j) in pairs.iter() {
        if mate[i] == NONE && mate[j] == NONE {
            (mate[i], mate[j]) = (j as u32, i as u32);
        }
    }
}

// Cosine of the deflection when arriving along an end with `away` vector `a` and leaving along `b`: 1 is straight on.
pub(crate) fn straightness(a: [i32; 2], b: [i32; 2]) -> f64 {
    let ([ax, ay], [bx, by]) = (a.map(i64::from), b.map(i64::from));
    let dot = -(ax * bx + ay * by) as f64;
    let norms = ((ax * ax + ay * ay) as f64).sqrt() * ((bx * bx + by * by) as f64).sqrt();
    dot / norms
}

// A stroke's start and end when they lie on a join cell border, with its terminal lines' geometry fields set.
pub(crate) fn cut_ends(c: &Ctx, chain: &[u32]) -> [Option<CutEnd>; 2] {
    let terminal = |entry: u32, leaving: bool| {
        let l = (entry >> 1) as usize;
        let end = usize::from((entry & 1 == 1) == leaving);
        let at = c.end((2 * l + end) as u32);
        if !on_border(at, c.level) {
            return None;
        }
        let k = &c.keys[l];
        let window = c.chunks[k.chunk as usize].window(k.index as usize);
        let cut = if end == 0 {
            window[0] > 0.0
        } else {
            window[1] < 1.0
        };
        let (block, j) = c.prep(l);
        Some(CutEnd {
            at,
            line: [k.id_hi, k.id_lo],
            part: k.part,
            away: block.lines[j].away[end],
            end: end as u8 | if cut { CutEnd::CUT } else { 0 },
            ..CutEnd::default()
        })
    };
    [
        terminal(chain[0], false),
        terminal(chain[chain.len() - 1], true),
    ]
}

// Open strokes run from the smaller end; a closed stroke starts at its smallest-id line, forward. In the order a
// walk over the ends in turn finds them: open strokes by their first free end, then closed ones by their first line.
fn walk(c: &Ctx, first: u32, partner: &[u32], timed: &(impl Fn(f64) + Sync)) -> Walked {
    let lines = partner.len() / 2;
    let line = |l: u32| first + l;
    // Appends the entries of the chain entered at local end `entry`; returns the end it leaves by.
    let follow = |entry: u32, out: &mut Vec<u32>| {
        let start = entry / 2;
        let mut e = entry;
        loop {
            let l = e / 2;
            out.push(line(l) << 1 | u32::from(e.is_multiple_of(2)));
            let next = partner[(e ^ 1) as usize];
            if next == NONE || next / 2 == start {
                return e ^ 1;
            }
            e = next;
        }
    };
    let terminal = |e: u32| {
        let k = &c.keys[(first + e / 2) as usize];
        (
            c.end(2 * first + e),
            k.id_hi,
            k.id_lo,
            k.part,
            k.piece,
            e % 2,
        )
    };
    // An open chain is walked from both of its free ends and kept from the smaller.
    let open: Vec<Walked> = (0..partner.len().div_ceil(SLICE))
        .into_par_iter()
        .map(|s| {
            let cpu = thread_cpu_s();
            let mut w = Walked::new();
            for e in (s * SLICE) as u32..((s + 1) * SLICE).min(partner.len()) as u32 {
                if partner[e as usize] != NONE {
                    continue;
                }
                let at = w.entries.len();
                let exit = follow(e, &mut w.entries);
                if exit < e {
                    w.entries.truncate(at);
                    continue;
                }
                if terminal(exit) < terminal(e) {
                    w.entries[at..].reverse();
                    w.entries[at..].iter_mut().for_each(|x| *x ^= 1);
                }
                w.bounds.push(w.entries.len() as u32);
            }
            timed(cpu);
            w
        })
        .collect();
    let cpu = thread_cpu_s();
    let mut w = Walked::new();
    w.entries.reserve(lines);
    for o in &open {
        w.append(o);
    }
    let mut seen = vec![false; lines];
    for &x in &w.entries {
        seen[((x >> 1) - first) as usize] = true;
    }
    for l in 0..lines {
        if !seen[l] {
            let at = w.entries.len();
            follow(2 * l as u32, &mut w.entries);
            for &x in &w.entries[at..] {
                seen[((x >> 1) - first) as usize] = true;
            }
            w.bounds.push(w.entries.len() as u32);
        }
    }
    timed(cpu);
    w
}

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

    // One stroke gathered, its ranges cut where `splits` (ascending, disjoint) give them a split
    // zoom, simplified and cut into `chunk`; with `tags`, each range's split zoom or NO_TAG.
    #[expect(clippy::too_many_arguments)]
    fn stroke(
        &mut self,
        c: &Ctx,
        ct: &CellTuples,
        chain: &[u32],
        splits: &[Split],
        limits: &kiln_settings::Limits,
        store: KeepZoom,
        chunk: &mut Chunk,
        tags: Option<&mut Vec<u32>>,
    ) {
        self.gather(c, ct, chain);
        self.split(splits);
        let key = stroke_key(c, chain);
        let class = c.class(chain[0]);
        self.put(key, class, limits, store, chunk, tags);
    }

    // Tags every range with the zoom of the split covering it, cutting ranges at split ends.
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
        limits: &kiln_settings::Limits,
        store: KeepZoom,
        chunk: &mut Chunk,
        tags: Option<&mut Vec<u32>>,
    ) {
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
        self.shaper.line(
            chunk,
            xy,
            &mut self.starts,
            limits.finest_tolerance_px,
            store,
            [local, 0, u32::from(class)],
        );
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
    }
}

// The smallest (id, source part, piece) of a chain's lines, as (high word, low word, part, piece).
pub(crate) fn stroke_key(c: &Ctx, chain: &[u32]) -> (u64, u64, u32, u32) {
    chain
        .iter()
        .map(|&e| c.line_key(e))
        .min()
        .expect("a chain has a line")
}

// A line's vertices with its boundaries inserted, in source direction, less the first or last.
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
