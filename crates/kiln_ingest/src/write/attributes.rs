use kiln_settings::AttrKind;
use kiln_store::{AttrMut, AttrSize, RANK_ROWS, SparseMut};
use rayon::prelude::*;

use crate::chunk::{AttrColumn, AttrValues};
use crate::{IngestError, Result};

struct SrcCol<'a> {
    valid: &'a [u64],
    // Set bits before each word.
    rank: Vec<u32>,
    values: SrcValues<'a>,
}

enum SrcValues<'a> {
    Bool(&'a [u64]),
    Int(&'a [i64]),
    Float(&'a [f64]),
    // offsets: values + 1 into bytes.
    Str(Vec<u32>, &'a [u8]),
    // lists: values + 1 into items; offsets: items + 1 into bytes.
    List(Vec<u32>, Vec<u32>, &'a [u8]),
}

fn prefix(lens: impl Iterator<Item = u32>) -> Vec<u32> {
    let mut at = 0;
    std::iter::once(0)
        .chain(lens.map(|n| {
            at += n;
            at
        }))
        .collect()
}

impl SrcCol<'_> {
    #[inline]
    fn slot(&self, i: u32) -> Option<usize> {
        let (w, bit) = ((i >> 6) as usize, i & 63);
        let word = self.valid[w];
        (word >> bit & 1 != 0)
            .then(|| (self.rank[w] + (word & ((1 << bit) - 1)).count_ones()) as usize)
    }
}

// Every chunk's columns, by `attr * chunks + chunk`.
pub(super) struct SrcCols<'a> {
    cols: Vec<SrcCol<'a>>,
    kinds: Vec<AttrKind>,
    chunks: usize,
}

impl<'a> SrcCols<'a> {
    pub(super) fn new(
        kinds: &[AttrKind],
        sources: impl Iterator<Item = &'a [AttrColumn]>,
    ) -> SrcCols<'a> {
        let sources: Vec<&[AttrColumn]> = sources.collect();
        let m = sources.len();
        let cols = (0..kinds.len() * m)
            .into_par_iter()
            .map(|j| {
                let (a, c) = (j / m, j % m);
                let col = &sources[c][a];
                let rank = prefix(col.valid.iter().map(|w| w.count_ones()));
                let values = match &col.values {
                    AttrValues::Bool(b) => SrcValues::Bool(b),
                    AttrValues::Int(v) => SrcValues::Int(v),
                    AttrValues::Float(v) => SrcValues::Float(v),
                    AttrValues::Str { lens, bytes } => {
                        SrcValues::Str(prefix(lens.iter().copied()), bytes)
                    }
                    AttrValues::List {
                        counts,
                        lens,
                        bytes,
                    } => {
                        let per = if kinds[a] == AttrKind::StringMap {
                            2
                        } else {
                            1
                        };
                        SrcValues::List(
                            prefix(counts.iter().map(|n| n * per)),
                            prefix(lens.iter().copied()),
                            bytes,
                        )
                    }
                };
                SrcCol {
                    valid: &col.valid,
                    rank,
                    values,
                }
            })
            .collect();
        SrcCols {
            cols,
            kinds: kinds.iter().map(|k| k.stored()).collect(),
            chunks: m,
        }
    }

    fn col(&self, a: usize) -> &[SrcCol<'a>] {
        &self.cols[a * self.chunks..(a + 1) * self.chunks]
    }

    pub(super) fn size(&self, a: usize, dropped: &[[u32; 2]]) -> Result<AttrSize> {
        let (mut values, mut items, mut bytes) = (0usize, 0usize, 0usize);
        for s in self.col(a) {
            let n = s.rank.last().copied().unwrap_or(0) as usize;
            values += n;
            match &s.values {
                SrcValues::Str(off, _) => bytes += off[n] as usize,
                SrcValues::List(lists, off, _) => {
                    items += lists[n] as usize;
                    bytes += off[lists[n] as usize] as usize;
                }
                _ => {}
            }
        }
        for &[c, i] in dropped {
            let s = &self.col(a)[c as usize];
            let Some(k) = s.slot(i) else {
                continue;
            };
            values -= 1;
            match &s.values {
                SrcValues::Str(off, _) => bytes -= (off[k + 1] - off[k]) as usize,
                SrcValues::List(lists, off, _) => {
                    let (first, last) = (lists[k] as usize, lists[k + 1] as usize);
                    items -= last - first;
                    bytes -= (off[last] - off[first]) as usize;
                }
                _ => {}
            }
        }
        if bytes > u32::MAX as usize || items > u32::MAX as usize {
            return Err(IngestError::Data(
                "an attribute column of a shard holds more than 4 GiB".into(),
            ));
        }
        Ok(match self.kinds[a] {
            AttrKind::Bool => AttrSize::Bool { values },
            AttrKind::Int => AttrSize::Int { values },
            AttrKind::Float => AttrSize::Float { values },
            AttrKind::String => AttrSize::Str { values, bytes },
            _ => AttrSize::List {
                values,
                items,
                bytes,
            },
        })
    }

    pub(super) fn gather(&self, a: usize, order: &[[u32; 2]], out: AttrMut) {
        let src = self.col(a);
        match out {
            AttrMut::Null => {}
            AttrMut::Bool(sparse, bits) => each(order, src, sparse, |s, k, j| {
                let SrcValues::Bool(b) = s.values else {
                    unreachable!()
                };
                bits[j >> 6] |= (b[k >> 6] >> (k & 63) & 1) << (j & 63);
            }),
            AttrMut::Int(sparse, out) => each(order, src, sparse, |s, k, j| {
                let SrcValues::Int(v) = s.values else {
                    unreachable!()
                };
                out[j] = v[k];
            }),
            AttrMut::Float(sparse, out) => each(order, src, sparse, |s, k, j| {
                let SrcValues::Float(v) = s.values else {
                    unreachable!()
                };
                out[j] = v[k];
            }),
            AttrMut::Str(sparse, offsets, bytes) => {
                let mut at = 0usize;
                offsets[0] = 0;
                each(order, src, sparse, |s, k, j| {
                    let SrcValues::Str(off, b) = &s.values else {
                        unreachable!()
                    };
                    let v = &b[off[k] as usize..off[k + 1] as usize];
                    bytes[at..at + v.len()].copy_from_slice(v);
                    at += v.len();
                    offsets[j + 1] = at as u32;
                });
            }
            AttrMut::List(sparse, lists, offsets, bytes) => {
                let (mut item, mut at) = (0usize, 0usize);
                lists[0] = 0;
                offsets[0] = 0;
                each(order, src, sparse, |s, k, j| {
                    let SrcValues::List(l, off, b) = &s.values else {
                        unreachable!()
                    };
                    let (first, last) = (l[k] as usize, l[k + 1] as usize);
                    let v = &b[off[first] as usize..off[last] as usize];
                    bytes[at..at + v.len()].copy_from_slice(v);
                    for o in &off[first + 1..=last] {
                        item += 1;
                        offsets[item] = (at as u32) + o - off[first];
                    }
                    at += v.len();
                    lists[j + 1] = item as u32;
                });
            }
        }
    }
}

// Valid bits and ranks of the rows in `order`; `put(src, value, slot)` copies each non-null value.
#[inline]
fn each(
    order: &[[u32; 2]],
    src: &[SrcCol],
    out: SparseMut,
    mut put: impl FnMut(&SrcCol, usize, usize),
) {
    let mut j = 0usize;
    for (r, &[c, i]) in order.iter().enumerate() {
        if r % RANK_ROWS as usize == 0 {
            out.rank[r / RANK_ROWS as usize] = j as u32;
        }
        let s = &src[c as usize];
        if let Some(k) = s.slot(i) {
            out.valid[r >> 6] |= 1 << (r & 63);
            put(s, k, j);
            j += 1;
        }
    }
}
