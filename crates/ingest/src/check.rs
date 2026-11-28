// `--verify`: an order-independent checksum over the chunks and over what the store's views return.

use kiln_core::{DatasetId, KeepZoom, Pos};
use kiln_settings::AttrKind;
use kiln_store::{Head, ShardView, Store, Value};
use rayon::prelude::*;

use crate::chunk::{AttrColumn, AttrValues, Chunk};
use crate::write::class_keys;

const K0: u64 = 0x9e37_79b9_7f4a_7c15;
const K1: u64 = 0xc2b2_ae3d_27d4_eb4f;

struct Mix([u64; 2]);

fn fmix(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

impl Mix {
    fn new(tag: u64, id: [u64; 2]) -> Mix {
        let mut m = Mix([tag ^ K0, tag ^ K1]);
        m.add(id[0]);
        m.add(id[1]);
        m
    }

    #[inline]
    fn add(&mut self, w: u64) -> &mut Mix {
        self.0[0] = (self.0[0] ^ w).wrapping_mul(K0).rotate_left(29);
        self.0[1] = self.0[1].wrapping_add(w).wrapping_mul(K1).rotate_left(31) ^ self.0[0];
        self
    }

    fn bytes(&mut self, b: &[u8]) -> &mut Mix {
        self.add(b.len() as u64);
        for c in b.chunks(8) {
            let mut w = [0u8; 8];
            w[..c.len()].copy_from_slice(c);
            self.add(u64::from_le_bytes(w));
        }
        self
    }

    fn finish(&self) -> u128 {
        u128::from(fmix(self.0[0])) | u128::from(fmix(self.0[1] ^ self.0[0].rotate_left(17))) << 64
    }
}

pub(crate) fn class_hash(key: [Option<&[u8]>; 2]) -> u64 {
    let mut m = Mix::new(0, [0; 2]);
    for v in key {
        match v {
            Some(b) => m.bytes(b),
            None => m.add(u64::MAX),
        };
    }
    m.finish() as u64
}

pub(crate) fn shard_hash(name: &str) -> u64 {
    Mix::new(9, [0; 2]).bytes(name.as_bytes()).finish() as u64
}

fn feature(key: [u64; 2], head: Head, class: u64, parts: u64) -> u128 {
    Mix::new(1, key)
        .add(head.id[0])
        .add(head.id[1])
        .add(head.tiebreak)
        .add(head.fact.to_bits())
        .add(class)
        .add(parts)
        .finish()
}

pub(crate) fn head_delta(shard: u64, row: u32, class: u64, old: Head, new: Head) -> u128 {
    let key = [shard, u64::from(row)];
    feature(key, new, class, 1).wrapping_sub(feature(key, old, class, 1))
}

fn part(key: [u64; 2], k: u64, size: f64, polygon: u32, role: u8, keep: KeepZoom) -> u128 {
    Mix::new(2, key)
        .add(k)
        .add(size.to_bits())
        .add(u64::from(polygon))
        .add(u64::from(role))
        .add(keep.0 as u64)
        .finish()
}

struct Piece<'a> {
    part: u32,
    cell: u64,
    offset: u32,
    left: u16,
    right: u16,
    flags: u8,
    corner: i8,
    bbox: [i16; 4],
    class: u64,
    keep: KeepZoom,
    xy: &'a [Pos],
    vertex_keep: &'a [KeepZoom],
    along: &'a [u32],
}

fn piece(key: [u64; 2], p: Piece) -> u128 {
    let mut m = Mix::new(3, key);
    m.add(u64::from(p.part))
        .add(p.cell)
        .add(u64::from(p.offset))
        .add(u64::from(p.left) << 16 | u64::from(p.right))
        .add(u64::from(p.flags))
        .add(p.corner as u64)
        .add(u64::from_le_bytes(bytemuck::cast(p.bbox)))
        .add(p.class)
        .add(p.keep.0 as u64)
        .add(p.xy.len() as u64);
    for (xy, k) in p.xy.iter().zip(p.vertex_keep) {
        m.add(u64::from(xy[0]) << 32 | u64::from(xy[1]))
            .add(k.0 as u64);
    }
    m.add(p.along.len() as u64);
    for &a in p.along {
        m.add(u64::from(a));
    }
    m.finish()
}

fn interior(key: [u64; 2], node: u64, part: u32, winding: i8) -> u128 {
    Mix::new(4, key)
        .add(node)
        .add(u64::from(part))
        .add(winding as u64)
        .finish()
}

fn wide(key: [u64; 2], lo: Pos, hi: Pos) -> u128 {
    Mix::new(8, key)
        .add(u64::from(lo[0]) << 32 | u64::from(lo[1]))
        .add(u64::from(hi[0]) << 32 | u64::from(hi[1]))
        .finish()
}

fn attr(key: [u64; 2], a: usize) -> Mix {
    let mut m = Mix::new(5, key);
    m.add(a as u64);
    m
}

fn tuple_field(a: usize) -> Mix {
    let mut m = Mix::new(7, [0; 2]);
    m.add(a as u64);
    m
}

fn range(key: [u64; 2], k: u64, start: u32, tuple: u128) -> u128 {
    Mix::new(6, key)
        .add(k)
        .add(u64::from(start))
        .add(tuple as u64)
        .add((tuple >> 64) as u64)
        .finish()
}

// `f(row, hash)` for every non-null row of a chunk column, the hash begun by `mix(row)`.
fn each_hashed(
    kind: AttrKind,
    col: &AttrColumn,
    rows: usize,
    mut mix: impl FnMut(usize) -> Mix,
    mut f: impl FnMut(usize, u128),
) {
    let (mut k, mut item, mut byte) = (0usize, 0usize, 0usize);
    for i in 0..rows {
        if col.valid.get(i >> 6).is_none_or(|w| w >> (i & 63) & 1 == 0) {
            continue;
        }
        let mut m = mix(i);
        match &col.values {
            AttrValues::Bool(b) => m.add(1).add(b[k >> 6] >> (k & 63) & 1),
            AttrValues::Int(v) => m.add(2).add(v[k] as u64),
            AttrValues::Float(v) => m.add(3).add(v[k].to_bits()),
            AttrValues::Str { lens, bytes } => {
                let len = lens[k] as usize;
                m.add(4).bytes(&bytes[byte..byte + len]);
                byte += len;
                &mut m
            }
            AttrValues::List {
                counts,
                lens,
                bytes,
            } => {
                let map = kind == AttrKind::StringMap;
                let n = counts[k] as usize * if map { 2 } else { 1 };
                m.add(if map { 6 } else { 5 }).add(n as u64);
                for &len in &lens[item..item + n] {
                    m.bytes(&bytes[byte..byte + len as usize]);
                    byte += len as usize;
                }
                item += n;
                &mut m
            }
        };
        k += 1;
        f(i, m.finish());
    }
}

fn value_hash(mut m: Mix, v: Value, map: bool) -> u128 {
    match v {
        Value::Bool(b) => m.add(1).add(u64::from(b)),
        Value::Int(v) => m.add(2).add(v as u64),
        Value::Float(v) => m.add(3).add(v.to_bits()),
        Value::Str(b) => m.add(4).bytes(b),
        Value::List(items) | Value::Map(items) => {
            m.add(if map { 6 } else { 5 }).add(items.len() as u64);
            for b in items {
                m.bytes(b);
            }
            &mut m
        }
    };
    m.finish()
}

fn sum(items: impl Iterator<Item = u128>) -> u128 {
    items.fold(0, u128::wrapping_add)
}

pub(crate) fn chunks(
    attrs: &[AttrKind],
    tuples: &[AttrKind],
    chunks: &[Chunk],
    row_of: &[u32],
    base: &[u32],
    shard: u64,
) -> u128 {
    let row = |ci: usize, i: usize| row_of[base[ci] as usize + i];
    let kept = |ci: usize, i: usize| row(ci, i) != u32::MAX;
    let key = |ci: usize, i: usize| [shard, u64::from(row(ci, i))];
    // Per chunk, the hashes of the tuple table in force, by local tuple id.
    let tables: Vec<Vec<u128>> = chunks
        .par_iter()
        .map(|c| {
            let Some(t) = &c.tuples else {
                return Vec::new();
            };
            let mut h = vec![0u128; t.len as usize];
            for (a, (col, &kind)) in t.columns.iter().zip(tuples).enumerate() {
                each_hashed(
                    kind,
                    col,
                    h.len(),
                    |_| tuple_field(a),
                    |row, v| {
                        h[row] = h[row].wrapping_add(v);
                    },
                );
            }
            h
        })
        .collect();
    let mut owner = 0;
    let owners: Vec<usize> = (0..chunks.len())
        .map(|c| {
            if chunks[c].tuples.is_some() {
                owner = c;
            }
            owner
        })
        .collect();
    chunks
        .par_iter()
        .enumerate()
        .map(|(ci, c)| {
            let classes: Vec<u64> = class_keys(&c.classes).map(class_hash).collect();
            let mut total = 0u128;
            let mut add = |v: u128| total = total.wrapping_add(v);
            for (i, f) in c.features.iter().enumerate() {
                if !kept(ci, i) {
                    continue;
                }
                let key = key(ci, i);
                let parts = &c.parts[f.part as usize..(f.part + f.parts) as usize];
                let head = Head {
                    id: f.id,
                    tiebreak: f.tiebreak,
                    fact: f.fact,
                };
                add(feature(
                    key,
                    head,
                    classes[usize::from(f.class)],
                    u64::from(f.parts),
                ));
                for (k, p) in (0u64..).zip(parts) {
                    add(part(key, k, p.size, p.polygon, p.role, p.keep));
                }
                let table = &tables[owners[ci]];
                let ranges = &c.ranges[f.range as usize..(f.range + f.ranges) as usize];
                for (k, r) in (0u64..).zip(ranges) {
                    add(range(key, k, r.start, table[r.tuple as usize]));
                }
            }
            let mut at = 0;
            for p in &c.pieces {
                while c.features[at].local != p.local {
                    at += 1;
                }
                if !kept(ci, at) {
                    continue;
                }
                let f = &c.features[at];
                let own = &c.parts[(f.part + p.part) as usize];
                let outer = &c.parts[(f.part + own.polygon) as usize];
                let vertices = p.vertex as usize..(p.vertex + p.count) as usize;
                add(piece(
                    key(ci, at),
                    Piece {
                        part: p.part,
                        cell: u64::from(p.cell),
                        offset: p.offset,
                        left: p.left,
                        right: p.right,
                        flags: p.flags,
                        corner: p.corner,
                        bbox: p.bbox,
                        class: classes[usize::from(p.class)],
                        keep: own.keep.max(outer.keep),
                        xy: &c.xy[vertices.clone()],
                        vertex_keep: &c.keep[vertices.clone()],
                        along: c.along.get(vertices).unwrap_or_default(),
                    },
                ));
            }
            let mut at = 0;
            for d in &c.interiors {
                while c.features[at].local != d.local {
                    at += 1;
                }
                if kept(ci, at) {
                    add(interior(key(ci, at), d.key, d.part, d.winding));
                }
            }
            for d in &c.wide {
                let i = d.feature as usize;
                if kept(ci, i) {
                    add(wide(key(ci, i), d.lo, d.hi));
                }
            }
            for (a, (col, &kind)) in c.attrs.iter().zip(attrs).enumerate() {
                let rows = c.features.len();
                each_hashed(
                    kind,
                    col,
                    rows,
                    |i| attr(key(ci, i), a),
                    |i, v| {
                        if kept(ci, i) {
                            add(v);
                        }
                    },
                );
            }
            total
        })
        .reduce(|| 0, u128::wrapping_add)
}

// The same checksum over what the reader returns for every shard of the dataset.
pub(crate) fn store(store: &Store, ds: DatasetId) -> u128 {
    let Some(view) = store.dataset(ds) else {
        return 0;
    };
    let attrs: Vec<_> = view
        .manifest
        .attributes
        .iter()
        .map(|a| view.attribute(&a.path).expect("a listed attribute"))
        .collect();
    view.shards
        .par_iter()
        .map(|s| shard(s, &attrs))
        .reduce(|| 0, u128::wrapping_add)
}

fn shard(s: &ShardView, attrs: &[kiln_store::Attr]) -> u128 {
    let classes: Vec<u64> = (0..s.class_count() as u16)
        .map(|c| class_hash(s.class(c)))
        .collect();
    let shard = shard_hash(&s.entry.name);
    let key = |row: u32| [shard, u64::from(row)];
    let columns: Vec<_> = attrs.iter().map(|&a| s.column(a)).collect();
    let tuple_columns: Vec<_> = attrs.iter().map(|&a| s.tuple_column(a)).collect();
    let tuples: Vec<u128> = (0..s.tuple_count() as u32)
        .into_par_iter()
        .map(|t| {
            let mut h = 0u128;
            for (a, col) in tuple_columns.iter().enumerate() {
                if let Some(v) = col.get(t) {
                    let map = matches!(col, kiln_store::Column::Map(..));
                    h = h.wrapping_add(value_hash(tuple_field(a), v, map));
                }
            }
            h
        })
        .collect();
    let rows = s.features();
    let features = (0..rows.len() as u32)
        .into_par_iter()
        .map(|r| {
            let f = s.feature(r);
            let parts = s.parts(r);
            let key = key(r);
            let head = Head {
                id: f.id,
                tiebreak: f.tiebreak,
                fact: f.fact,
            };
            let mut total = feature(key, head, classes[usize::from(f.class)], parts.len() as u64);
            for ((k, p), &keep) in (0u64..).zip(parts).zip(s.part_keep(r)) {
                total = total.wrapping_add(part(key, k, p.size, p.polygon, p.role, keep));
            }
            for (k, g) in (0u64..).zip(s.ranges(r)) {
                total = total.wrapping_add(range(key, k, g.start, tuples[g.tuple as usize]));
            }
            if let Some(b) = s.wide_box(r) {
                total = total.wrapping_add(wide(key, [b[0], b[1]], [b[2], b[3]]));
            }
            for (a, col) in columns.iter().enumerate() {
                let Some(v) = col.get(r) else {
                    continue;
                };
                let map = matches!(col, kiln_store::Column::Map(..));
                total = total.wrapping_add(value_hash(attr(key, a), v, map));
            }
            total
        })
        .reduce(|| 0, u128::wrapping_add);
    let cells = (0..s.entry.cells as usize)
        .into_par_iter()
        .map(|i| {
            let cell = s.cell(i);
            let mut run = 0;
            sum((0..cell.pieces.len()).map(|j| {
                while cell.runs[run].end as usize <= j {
                    run += 1;
                }
                let p = &cell.pieces[j];
                let v = cell.vertices(j);
                piece(
                    key(p.feature),
                    Piece {
                        part: p.part,
                        cell: cell.hilbert,
                        offset: p.offset,
                        left: p.left,
                        right: p.right,
                        flags: p.flags,
                        corner: p.corner,
                        bbox: cell.bbox[j],
                        class: classes[usize::from(cell.runs[run].class)],
                        keep: cell.piece_keep[j],
                        xy: &cell.xy[v.clone()],
                        vertex_keep: &cell.keep[v.clone()],
                        along: cell.along.get(v).unwrap_or_default(),
                    },
                )
            }))
        })
        .reduce(|| 0, u128::wrapping_add);
    let (keys, rows) = s.interiors(0..u64::MAX >> 8);
    let interiors = sum(keys
        .iter()
        .zip(rows)
        .map(|(&k, r)| interior(key(r.feature), k, r.part, r.winding)));
    features.wrapping_add(cells).wrapping_add(interiors)
}
