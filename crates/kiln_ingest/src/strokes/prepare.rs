use std::collections::HashMap;
use std::ops::Range;

use kiln_core::{
    Counter, GRID_SHIFT, GRID_STEPS, Pos, WorldXY, grid_point, thread_cpu_s, unproject,
};
use kiln_math as math;
use kiln_settings::AttrKind;
use rayon::prelude::*;

use super::walk::Walked;
use super::{BATCH, NONE};
use crate::centre::{Matched, NO_TAG};
use crate::chunk::{AttrColumn, Chunk, LineChunk, RangedRec, Tuples};
use crate::tuple::{self, Interner, Table};

const PARTS: usize = 16;

#[derive(Clone, Copy)]
pub(super) struct Ins {
    pub(super) after: u32,
    pub(super) p: Pos,
}

// A line prepared for strokes; ins_end and range_end close its entries in the block.
#[derive(Clone, Copy, Default)]
pub(super) struct Prep {
    ins_end: u32,
    range_end: u32,
    pub(super) n: u32,
    pub(super) class: u16,
    pub(super) away: [[i32; 2]; 2],
}

// Per range its start in line numbering and its tuple in `table`.
#[derive(Default)]
pub(super) struct PrepBlock {
    pub(super) lines: Vec<Prep>,
    pub(super) ins: Vec<Ins>,
    pub(super) starts: Vec<u32>,
    pub(super) tuples: Vec<u32>,
    pub(super) table: Table,
}

impl PrepBlock {
    pub(super) fn ins(&self, j: usize) -> &[Ins] {
        let start = if j == 0 { 0 } else { self.lines[j - 1].ins_end };
        &self.ins[start as usize..self.lines[j].ins_end as usize]
    }

    pub(super) fn ranges(&self, j: usize) -> Range<usize> {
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
pub(super) struct PrepScratch {
    fractions: Vec<f64>,
    lengths: Vec<f64>,
    at: Vec<u32>,
    extents: Vec<Extent>,
    starts: Vec<u32>,
    items: Vec<[u32; 2]>,
    tuple: Vec<u8>,
}

// The tuples of one join cell, interned by bytes in PARTS partitions by hash; equal bytes have equal ids.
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
    pub(super) fn id(&self, block: usize, k: u32) -> u32 {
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

pub(super) fn put_int(out: &mut Vec<u8>, v: Option<u32>) {
    match v {
        None => out.push(0),
        Some(v) => {
            out.push(1);
            out.extend_from_slice(&i64::from(v).to_le_bytes());
        }
    }
}

pub(super) fn number_cells(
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

// Partition p takes the tuples hashing to p, in block order, so ids do not depend on the thread count.
pub(super) fn cell_tuples(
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

// Tuple rows in order of first use, one per distinct (tuple, tag) past `base`; the first chunk holds the table.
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

fn span(r: &RangedRec) -> Option<[f64; 2]> {
    let [a, b] = r.between;
    (r.whole == 0 && a.is_finite() && b.is_finite())
        .then(|| [a.min(b).clamp(0.0, 1.0), a.max(b).clamp(0.0, 1.0)])
}

pub(super) fn prepare(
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
pub(super) fn world(p: Pos) -> WorldXY {
    WorldXY::from(p)
}

pub(super) fn delta(a: WorldXY, b: WorldXY) -> (f64, f64) {
    (b.x as f64 - a.x as f64, f64::from(b.y) - f64::from(a.y))
}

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

pub(crate) fn on_border(p: Pos, level: u8) -> bool {
    let side = GRID_STEPS >> level;
    p[0].is_multiple_of(side) || p[1].is_multiple_of(side)
}

// A boundary on an existing vertex or an earlier boundary reuses it; returns the vertex count.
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
