// `--verify`: an order-independent checksum over what the chunks hold and over what the store's views return.

use kiln_core::{DatasetId, KeepZoom, Pos};
use kiln_settings::AttrKind;
use kiln_store::{ShardView, Store, Value};
use rayon::prelude::*;

use crate::chunk::{AttrValues, Chunk};
use crate::plan::MappedDataset;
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

fn class(key: [Option<&[u8]>; 2]) -> u64 {
    let mut m = Mix::new(0, [0; 2]);
    for v in key {
        match v {
            Some(b) => m.bytes(b),
            None => m.add(u64::MAX),
        };
    }
    m.finish() as u64
}

fn feature(id: [u64; 2], tiebreak: u64, fact: f64, class: u64, parts: u64) -> u128 {
    Mix::new(1, id)
        .add(tiebreak)
        .add(fact.to_bits())
        .add(class)
        .add(parts)
        .finish()
}

fn part(id: [u64; 2], k: u64, size: f64, polygon: u32, role: u8, keep: KeepZoom) -> u128 {
    Mix::new(2, id)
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
    bbox: [i16; 4],
    class: u64,
    keep: KeepZoom,
    xy: &'a [Pos],
    vertex_keep: &'a [KeepZoom],
}

fn piece(id: [u64; 2], p: Piece) -> u128 {
    let mut m = Mix::new(3, id);
    m.add(u64::from(p.part))
        .add(p.cell)
        .add(u64::from(p.offset))
        .add(u64::from(p.left) << 16 | u64::from(p.right))
        .add(u64::from(p.flags))
        .add(u64::from_le_bytes(bytemuck::cast(p.bbox)))
        .add(p.class)
        .add(p.keep.0 as u64)
        .add(p.xy.len() as u64);
    for (xy, k) in p.xy.iter().zip(p.vertex_keep) {
        m.add(u64::from(xy[0]) << 32 | u64::from(xy[1]))
            .add(k.0 as u64);
    }
    m.finish()
}

fn interior(id: [u64; 2], key: u64, part: u32) -> u128 {
    Mix::new(4, id).add(key).add(u64::from(part)).finish()
}

fn attr(id: [u64; 2], a: usize) -> Mix {
    let mut m = Mix::new(5, id);
    m.add(a as u64);
    m
}

fn sum(items: impl Iterator<Item = u128>) -> u128 {
    items.fold(0, u128::wrapping_add)
}

// The kept features of a shard's chunks, as the store should return them.
pub(crate) fn chunks(ds: &MappedDataset, chunks: &[Chunk], row_of: &[u32], base: &[u32]) -> u128 {
    let kept = |ci: usize, i: usize| row_of[base[ci] as usize + i] != u32::MAX;
    chunks
        .par_iter()
        .enumerate()
        .map(|(ci, c)| {
            let classes: Vec<u64> = class_keys(&c.classes).map(class).collect();
            let mut total = 0u128;
            let mut add = |v: u128| total = total.wrapping_add(v);
            for (i, f) in c.features.iter().enumerate() {
                if !kept(ci, i) {
                    continue;
                }
                let parts = &c.parts[f.part as usize..(f.part + f.parts) as usize];
                add(feature(
                    f.id,
                    f.tiebreak,
                    f.fact,
                    classes[usize::from(f.class)],
                    u64::from(f.parts),
                ));
                for (k, p) in (0u64..).zip(parts) {
                    add(part(f.id, k, p.size, p.polygon, p.role, p.keep));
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
                    f.id,
                    Piece {
                        part: p.part,
                        cell: u64::from(p.cell),
                        offset: p.offset,
                        left: p.left,
                        right: p.right,
                        flags: p.flags as u8,
                        bbox: p.bbox,
                        class: classes[usize::from(p.class)],
                        keep: own.keep.max(outer.keep),
                        xy: &c.xy[vertices.clone()],
                        vertex_keep: &c.keep[vertices],
                    },
                ));
            }
            let mut at = 0;
            for d in &c.interiors {
                while c.features[at].local != d.local {
                    at += 1;
                }
                if kept(ci, at) {
                    add(interior(c.features[at].id, d.key, d.part));
                }
            }
            for (a, col) in c.attrs.iter().enumerate() {
                let (mut k, mut item, mut byte) = (0usize, 0usize, 0usize);
                for (i, f) in c.features.iter().enumerate() {
                    if col.valid[i >> 6] >> (i & 63) & 1 == 0 {
                        continue;
                    }
                    let mut m = attr(f.id, a);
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
                            let map = ds.attrs[a].kind == AttrKind::StringMap;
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
                    if kept(ci, i) {
                        add(m.finish());
                    }
                }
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
        .map(|c| class(s.class(c)))
        .collect();
    let columns: Vec<_> = attrs.iter().map(|&a| s.column(a)).collect();
    let rows = s.features();
    let features = (0..rows.len() as u32)
        .into_par_iter()
        .map(|r| {
            let f = s.feature(r);
            let parts = s.parts(r);
            let mut total = feature(
                f.id,
                f.tiebreak,
                f.fact,
                classes[usize::from(f.class)],
                parts.len() as u64,
            );
            for ((k, p), &keep) in (0u64..).zip(parts).zip(s.part_keep(r)) {
                total = total.wrapping_add(part(f.id, k, p.size, p.polygon, p.role, keep));
            }
            for (a, col) in columns.iter().enumerate() {
                let Some(v) = col.get(r) else {
                    continue;
                };
                let mut m = attr(f.id, a);
                match v {
                    Value::Bool(b) => m.add(1).add(u64::from(b)),
                    Value::Int(v) => m.add(2).add(v as u64),
                    Value::Float(v) => m.add(3).add(v.to_bits()),
                    Value::Str(b) => m.add(4).bytes(b),
                    Value::List(items) | Value::Map(items) => {
                        let map = matches!(col, kiln_store::Column::Map(..));
                        m.add(if map { 6 } else { 5 }).add(items.len() as u64);
                        for b in items {
                            m.bytes(b);
                        }
                        &mut m
                    }
                };
                total = total.wrapping_add(m.finish());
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
                    s.feature(p.feature).id,
                    Piece {
                        part: p.part,
                        cell: cell.hilbert,
                        offset: p.offset,
                        left: p.left,
                        right: p.right,
                        flags: p.flags,
                        bbox: cell.bbox[j],
                        class: classes[usize::from(cell.runs[run].class)],
                        keep: cell.piece_keep[j],
                        xy: &cell.xy[v.clone()],
                        vertex_keep: &cell.keep[v],
                    },
                )
            }))
        })
        .reduce(|| 0, u128::wrapping_add);
    let (keys, rows) = s.interiors(0..u64::MAX >> 8);
    let interiors = sum(keys
        .iter()
        .zip(rows)
        .map(|(&k, r)| interior(s.feature(r.feature).id, k, r.part)));
    features.wrapping_add(cells).wrapping_add(interiors)
}
