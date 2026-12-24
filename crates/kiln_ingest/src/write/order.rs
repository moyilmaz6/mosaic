use kiln_store::{BLOCK, WideRow};
use rayon::prelude::*;

use super::classes::Classes;
use super::{DROPPED, split_mut};
use crate::chunk::{Chunk, PieceDesc};

#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
struct FeatKey {
    tiebreak: u64,
    id_hi: u64,
    id_lo: u64,
    part: u32,
    piece: u32,
    // chunk << 32 | index: source order.
    src: u64,
}

pub(super) struct FeatureOrder {
    // [chunk, index] per row.
    pub(super) order: Vec<[u32; 2]>,
    // Row by `base[chunk] + index`, DROPPED for a copy.
    pub(super) row_of: Vec<u32>,
    pub(super) base: Vec<u32>,
    // n + 1 entries each.
    pub(super) first_part: Vec<u32>,
    pub(super) first_range: Vec<u32>,
    pub(super) dropped: Vec<[u32; 2]>,
}

impl FeatureOrder {
    pub(super) fn new(chunks: &[Chunk]) -> FeatureOrder {
        let mut base = Vec::with_capacity(chunks.len());
        let mut n = 0u32;
        for c in chunks {
            base.push(n);
            n += c.features.len() as u32;
        }
        let mut keys = vec![FeatKey::default(); n as usize];
        split_mut(&mut keys, chunks.iter().map(|c| c.features.len()))
            .into_par_iter()
            .zip(chunks)
            .enumerate()
            .for_each(|(ci, (out, c))| {
                for ((i, f), k) in (0u64..).zip(&c.features).zip(out) {
                    *k = FeatKey {
                        tiebreak: f.tiebreak,
                        id_hi: f.id[1],
                        id_lo: f.id[0],
                        part: f.source_part,
                        piece: f.piece,
                        src: (ci as u64) << 32 | i,
                    };
                }
            });
        keys.par_sort_unstable();
        let mut order = Vec::with_capacity(keys.len());
        let mut row_of = vec![DROPPED; keys.len()];
        let mut first_part = Vec::with_capacity(keys.len() + 1);
        let mut first_range = Vec::with_capacity(keys.len() + 1);
        let mut dropped = Vec::new();
        let (mut parts, mut ranges) = (0u32, 0u32);
        let mut last = None;
        for k in &keys {
            let src = [(k.src >> 32) as u32, k.src as u32];
            let same = Some((k.tiebreak, k.id_hi, k.id_lo, k.part, k.piece));
            if last == same {
                dropped.push(src);
                continue;
            }
            last = same;
            row_of[(base[src[0] as usize] + src[1]) as usize] = order.len() as u32;
            order.push(src);
            first_part.push(parts);
            first_range.push(ranges);
            let f = &chunks[src[0] as usize].features[src[1] as usize];
            parts += f.parts;
            ranges += f.ranges;
        }
        first_part.push(parts);
        first_range.push(ranges);
        FeatureOrder {
            order,
            row_of,
            base,
            first_part,
            first_range,
            dropped,
        }
    }
}

// [cell << 17 | class << 1 | not ordinary, row << 32 | part, offset << 32 | piece index].
pub(super) type PieceKey = [u64; 3];
// [key, row << 32 | part], and the node's winding.
type InteriorKey = ([u64; 2], i8);

// Sorted piece and interior keys of the kept features, and the vertex count of their pieces.
pub(super) fn piece_order(
    chunks: &[Chunk],
    f: &FeatureOrder,
    classes: &Classes,
) -> (Vec<PieceKey>, Vec<InteriorKey>, usize) {
    let mut pieces = vec![[0u64; 3]; chunks.iter().map(|c| c.pieces.len()).sum()];
    let mut interiors = vec![([0u64; 2], 0i8); chunks.iter().map(|c| c.interiors.len()).sum()];
    let piece_slices = split_mut(&mut pieces, chunks.iter().map(|c| c.pieces.len()));
    let interior_slices = split_mut(&mut interiors, chunks.iter().map(|c| c.interiors.len()));
    let tallies: Vec<[usize; 3]> = piece_slices
        .into_par_iter()
        .zip(interior_slices)
        .zip(chunks)
        .enumerate()
        .map(|(ci, ((out, int_out), c))| {
            let rows = &f.row_of[f.base[ci] as usize..][..c.features.len()];
            let (mut at, mut vertices, mut dropped) = (0, 0, 0);
            let both = PieceDesc::LOCAL | PieceDesc::WHOLE;
            let mut ordinary = None;
            for ((j, p), k) in c.pieces.iter().enumerate().zip(out) {
                while c.features[at].local != p.local {
                    at += 1;
                    ordinary = None;
                }
                let row = rows[at];
                if row == DROPPED {
                    *k = [u64::MAX; 3];
                    dropped += 1;
                    continue;
                }
                let rest = !*ordinary.get_or_insert_with(|| {
                    c.pieces[j..]
                        .iter()
                        .take_while(|q| q.local == p.local)
                        .all(|q| q.flags & both == both)
                });
                *k = [
                    u64::from(p.cell) << 17
                        | u64::from(classes.code(ci, p.class)) << 1
                        | u64::from(rest),
                    u64::from(row) << 32 | u64::from(p.part),
                    u64::from(p.offset) << 32 | j as u64,
                ];
                vertices += p.count as usize;
            }
            let (mut at, mut int_dropped) = (0, 0);
            for (d, k) in c.interiors.iter().zip(int_out) {
                while c.features[at].local != d.local {
                    at += 1;
                }
                let row = rows[at];
                *k = if row == DROPPED {
                    int_dropped += 1;
                    ([u64::MAX; 2], 0)
                } else {
                    ([d.key, u64::from(row) << 32 | u64::from(d.part)], d.winding)
                };
            }
            [vertices, dropped, int_dropped]
        })
        .collect();
    let [vertices, dropped, int_dropped] = tallies
        .iter()
        .fold([0; 3], |a, t| [a[0] + t[0], a[1] + t[1], a[2] + t[2]]);
    rayon::join(
        || pieces.par_sort_unstable(),
        || interiors.par_sort_unstable(),
    );
    pieces.truncate(pieces.len() - dropped);
    interiors.truncate(interiors.len() - int_dropped);
    (pieces, interiors, vertices)
}

pub(super) fn wide_rows(chunks: &[Chunk], f: &FeatureOrder) -> Vec<WideRow> {
    let mut rows: Vec<WideRow> = chunks
        .iter()
        .enumerate()
        .flat_map(|(ci, c)| {
            c.wide.iter().filter_map(move |d| {
                let row = f.row_of[(f.base[ci] + d.feature) as usize];
                (row != DROPPED).then_some(WideRow {
                    feature: row,
                    lo: d.lo,
                    hi: d.hi,
                })
            })
        })
        .collect();
    rows.par_sort_unstable_by_key(|r| r.feature);
    rows
}

// (cells, class runs, block rows) of sorted piece keys.
pub(super) fn cell_counts(pieces: &[PieceKey]) -> (usize, usize, usize) {
    let (mut cells, mut runs, mut blocks) = (0, 0, 0);
    let (mut last, mut ordinary) = (None, 0);
    for k in pieces {
        match last {
            Some(h) if h >> 1 == k[0] >> 1 => {}
            Some(h) if h >> 17 == k[0] >> 17 => (runs, ordinary) = (runs + 1, 0),
            _ => (cells, runs, ordinary) = (cells + 1, runs + 1, 0),
        }
        if k[0] & 1 == 0 {
            blocks += usize::from(ordinary % BLOCK == 0);
            ordinary += 1;
        }
        last = Some(k[0]);
    }
    (cells, runs, blocks)
}
