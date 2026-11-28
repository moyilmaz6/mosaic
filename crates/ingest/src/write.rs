use kiln_core::{Counter, Counts, DatasetId, KeepZoom, Pos};
use kiln_settings::AttrKind;
use kiln_store::{
    AttrMut, AttrSize, BLOCK, CellRow, ClassEntry, ClassRun, FeatureRow, InteriorRow, KeepBuf,
    PartRow, PieceRow, RANK_ROWS, RangeRow, ShardBuf, ShardEntry, ShardMut, ShardSizes, SparseMut,
    StoreBuilder, WideRow, section,
};
use rayon::prelude::*;

use crate::chunk::{AttrColumn, AttrValues, Chunk, ClassDict, PieceDesc};
use crate::{IngestError, Result, check};

// Rows or pieces per parallel gather block.
const GATHER: usize = 16 * 1024;
pub(crate) const DROPPED: u32 = u32::MAX;

pub(crate) struct Written {
    pub entry: Option<ShardEntry>,
    pub counts: Counts,
    // The order-independent checksum of what the chunks hold, when verifying.
    pub check: u128,
    // The feature row of each wanted (chunk, feature), or DROPPED.
    pub rows: Vec<u32>,
}

// The tuple row of every chunk's first local tuple: chunks with a tuple table start one, the rest share the one before.
pub(crate) fn tuple_bases(chunks: &[Chunk]) -> (Vec<u32>, usize) {
    let (mut base, mut total) = (0u32, 0u32);
    let bases = chunks
        .iter()
        .map(|c| {
            if let Some(t) = &c.tuples {
                (base, total) = (total, total + t.len);
            }
            base
        })
        .collect();
    (bases, total as usize)
}

// Sorts one shard's chunks once on small keys, gathers every section straight into the file buffer, then hashes and writes it.
#[expect(clippy::too_many_arguments)]
pub(crate) fn write_shard(
    builder: &StoreBuilder,
    ds: DatasetId,
    attrs: &[AttrKind],
    tuples: &[AttrKind],
    name: &str,
    chunks: &[Chunk],
    verify: bool,
    want: &[[u32; 2]],
) -> Result<Written> {
    let mut counts = Counts::default();
    let classes = Classes::new(chunks)?;
    let features = FeatureOrder::new(chunks);
    let (tuple_base, tuple_rows) = tuple_bases(chunks);
    counts[Counter::DroppedDuplicateId] = features.dropped.len() as u64;
    let check = if verify {
        let shard = check::shard_hash(name);
        check::chunks(
            attrs,
            tuples,
            chunks,
            &features.row_of,
            &features.base,
            shard,
        )
    } else {
        0
    };
    let rows = want
        .iter()
        .map(|&[c, i]| features.row_of[(features.base[c as usize] + i) as usize])
        .collect();
    let n = features.order.len();
    if n == 0 {
        return Ok(Written {
            entry: None,
            counts,
            check,
            rows,
        });
    }
    let (pieces, interiors, vertices) = piece_order(chunks, &features, &classes);
    let (cells, runs, blocks) = cell_counts(&pieces);
    let wide = wide_rows(chunks, &features);
    let src = SrcCols::new(attrs, chunks.iter().map(|c| &c.attrs[..]));
    let owners: Vec<(usize, &[AttrColumn])> = (0..)
        .zip(chunks)
        .filter_map(|(c, chunk)| chunk.tuples.as_ref().map(|t| (c, &t.columns[..])))
        .collect();
    let tuple_src = SrcCols::new(tuples, owners.iter().map(|(_, cols)| *cols));
    let tuple_order: Vec<[u32; 2]> = (0u32..)
        .zip(&owners)
        .flat_map(|(o, &(c, _))| {
            let len = chunks[c].tuples.as_ref().map_or(0, |t| t.len);
            (0..len).map(move |i| [o, i])
        })
        .collect();
    let attr_sizes = (0..attrs.len())
        .map(|a| src.size(a, &features.dropped))
        .collect::<Result<Vec<_>>>()?;
    let tuple_attrs = (0..tuples.len())
        .map(|a| tuple_src.size(a, &[]))
        .collect::<Result<Vec<_>>>()?;
    let ranges = features.first_range[n] as usize;
    let sizes = ShardSizes {
        features: n,
        parts: features.first_part[n] as usize,
        pieces: pieces.len(),
        cells,
        runs,
        blocks,
        vertices,
        interiors: interiors.len(),
        classes: classes.entries.len(),
        class_bytes: classes.bytes.len(),
        wide: wide.len(),
        ranges,
        tuples: if ranges > 0 { tuple_rows } else { 0 },
        attrs: attr_sizes,
        tuple_attrs: if ranges > 0 { tuple_attrs } else { Vec::new() },
    };
    let mut shard = ShardBuf::new(&sizes);
    let mut keep = KeepBuf::new(sizes.parts, sizes.pieces, sizes.blocks);
    let (part_keep, piece_keep, block_keep) = keep.slices();
    let ShardMut {
        features: feature_rows,
        parts,
        pieces: piece_rows,
        bbox,
        cell_keys,
        cells: cell_rows,
        runs: class_runs,
        blocks: block_bbox,
        xy,
        keep: vertex_keep,
        interior_keys,
        interiors: interior_rows,
        classes: class_entries,
        class_bytes,
        wide: wide_out,
        first_range,
        ranges: range_rows,
        along,
        attrs: attr_out,
        tuple_attrs: tuple_out,
    } = shard.slices();
    rayon::scope(|s| {
        let (chunks, features, classes, src, pieces) = (chunks, &features, &classes, &src, &pieces);
        let (tuple_base, tuple_src, tuple_order) = (&tuple_base, &tuple_src, &tuple_order);
        s.spawn(move |_| {
            let out = FeatureOut {
                rows: feature_rows,
                parts,
                keep: part_keep,
                first_range,
                ranges: range_rows,
            };
            gather_features(chunks, features, classes, tuple_base, out)
        });
        s.spawn(move |_| {
            let mut out = PieceOut {
                pieces: piece_rows,
                bbox,
                keep: piece_keep,
                cell_keys,
                cells: cell_rows,
                runs: class_runs,
                blocks: block_bbox,
                block_keep,
            };
            let starts = walk_pieces(chunks, features, pieces, &mut out);
            copy_vertices(chunks, features, pieces, &starts, xy, vertex_keep, along);
        });
        s.spawn(move |_| {
            for ((&(k, winding), key), row) in
                interiors.iter().zip(interior_keys).zip(interior_rows)
            {
                *key = k[0];
                *row = InteriorRow {
                    feature: (k[1] >> 32) as u32,
                    part: k[1] as u32,
                    winding,
                    _0: [0; 3],
                };
            }
            class_entries.copy_from_slice(&classes.entries);
            class_bytes.copy_from_slice(&classes.bytes);
            wide_out.copy_from_slice(&wide);
        });
        s.spawn(move |_| {
            attr_out
                .into_par_iter()
                .enumerate()
                .for_each(|(a, out)| src.gather(a, &features.order, out));
        });
        s.spawn(move |_| {
            tuple_out
                .into_par_iter()
                .enumerate()
                .for_each(|(a, out)| tuple_src.gather(a, tuple_order, out));
        });
    });
    let entry = builder.write_shard(ds, name, &shard, &keep)?;
    let bytes = |tags: &[u32]| shard.section_bytes(|t| tags.contains(&t));
    let by_kind = [
        (Counter::BytesFeatures, bytes(&[section::FEATURES])),
        (
            Counter::BytesRanges,
            bytes(&[section::FIRST_RANGE, section::RANGES]),
        ),
        (Counter::BytesParts, bytes(&[section::PARTS])),
        (
            Counter::BytesPieces,
            bytes(&[
                section::PIECES,
                section::BBOX,
                section::BLOCK_BBOX,
                section::WIDE,
            ]),
        ),
        (Counter::BytesVertices, bytes(&[section::XY, section::KEEP])),
        (Counter::BytesAlong, bytes(&[section::ALONG])),
        (
            Counter::BytesAttributes,
            shard.section_bytes(|t| (section::attr(0, 0)..section::tuple(0, 0)).contains(&t)),
        ),
        (
            Counter::BytesTuples,
            shard.section_bytes(|t| t >= section::tuple(0, 0)),
        ),
        (
            Counter::BytesCells,
            bytes(&[section::CELL_KEYS, section::CELLS, section::RUNS]),
        ),
        (
            Counter::BytesInteriors,
            bytes(&[section::INTERIOR_KEYS, section::INTERIORS]),
        ),
    ];
    let mut kinds = 0;
    for (c, b) in by_kind {
        counts[c] = b;
        kinds += b;
    }
    counts[Counter::BytesOther] = entry.bytes - kinds;
    counts[Counter::BytesKeeps] = entry.keep_bytes;
    counts[Counter::ShardsWritten] = 1;
    counts[Counter::FeaturesWritten] = entry.features;
    counts[Counter::PartsWritten] = entry.parts;
    counts[Counter::PiecesWritten] = entry.pieces;
    counts[Counter::CellsWritten] = entry.cells;
    counts[Counter::VerticesWritten] = entry.vertices;
    counts[Counter::InteriorsWritten] = entry.interiors;
    counts[Counter::RangesWritten] = entry.ranges;
    counts[Counter::TuplesWritten] = entry.tuples;
    Ok(Written {
        entry: Some(entry),
        counts,
        check,
        rows,
    })
}

// Splits `s` into consecutive slices of the given lengths.
fn split_mut<T>(mut s: &mut [T], lens: impl Iterator<Item = usize>) -> Vec<&mut [T]> {
    lens.map(|n| {
        let (a, b) = std::mem::take(&mut s).split_at_mut(n);
        s = b;
        a
    })
    .collect()
}

// The shard's class dictionary: the sorted union of the chunks' keys, so codes order as their strings do.
pub(crate) struct Classes {
    // Shard code by `base[chunk] + chunk code`.
    pub map: Vec<u16>,
    pub base: Vec<u32>,
    entries: Vec<ClassEntry>,
    bytes: Vec<u8>,
}

pub(crate) fn class_keys(d: &ClassDict) -> impl Iterator<Item = [Option<&[u8]>; 2]> {
    let mut at = 0;
    d.lens.iter().map(move |lens| {
        lens.map(|len| {
            (len != ClassDict::NONE).then(|| {
                let b = &d.bytes[at..at + len as usize];
                at += len as usize;
                b
            })
        })
    })
}

impl Classes {
    fn new(chunks: &[Chunk]) -> Result<Classes> {
        Classes::of(chunks.iter().map(|c| &c.classes))
    }

    pub fn of<'a>(dicts: impl Iterator<Item = &'a ClassDict>) -> Result<Classes> {
        let mut base = Vec::new();
        let mut keys = Vec::new();
        for d in dicts {
            base.push(keys.len() as u32);
            keys.extend(class_keys(d));
        }
        let mut sorted: Vec<u32> = (0..keys.len() as u32).collect();
        sorted.sort_unstable_by_key(|&k| keys[k as usize]);
        let mut map = vec![0u16; keys.len()];
        let (mut entries, mut bytes) = (Vec::new(), Vec::new());
        let mut last = None;
        for k in sorted {
            let key = keys[k as usize];
            if last != Some(key) {
                let mut put = |v: Option<&[u8]>| {
                    v.map_or([0, ClassEntry::NONE], |b| {
                        bytes.extend_from_slice(b);
                        [(bytes.len() - b.len()) as u32, b.len() as u32]
                    })
                };
                let subtype = put(key[0]);
                entries.push(ClassEntry {
                    subtype,
                    class: put(key[1]),
                });
                last = Some(key);
            }
            map[k as usize] = u16::try_from(entries.len() - 1)
                .map_err(|_| IngestError::Source("more than 65536 classes in a shard".into()))?;
        }
        Ok(Classes {
            map,
            base,
            entries,
            bytes,
        })
    }

    #[inline]
    pub fn code(&self, chunk: usize, local: u16) -> u16 {
        self.map[self.base[chunk] as usize + usize::from(local)]
    }

    // The keys in code order.
    pub fn keys(&self) -> impl Iterator<Item = [Option<&[u8]>; 2]> {
        self.entries.iter().map(|e| {
            [e.subtype, e.class].map(|[start, len]| {
                (len != ClassEntry::NONE)
                    .then(|| &self.bytes[start as usize..(start + len) as usize])
            })
        })
    }
}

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

struct FeatureOrder {
    // [chunk, index] per row.
    order: Vec<[u32; 2]>,
    // Row by `base[chunk] + index`, DROPPED for a copy.
    row_of: Vec<u32>,
    base: Vec<u32>,
    // n + 1 entries each.
    first_part: Vec<u32>,
    first_range: Vec<u32>,
    dropped: Vec<[u32; 2]>,
}

impl FeatureOrder {
    fn new(chunks: &[Chunk]) -> FeatureOrder {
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

// [cell << 17 | class << 1 | not ordinary, row << 32 | part, offset << 32 | chunk piece index]; the row gives the chunk.
type PieceKey = [u64; 3];
// [key, row << 32 | part], and the node's winding.
type InteriorKey = ([u64; 2], i8);

// Sorted piece and interior keys of the kept features, and the vertex count of their pieces.
fn piece_order(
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

// The kept features' boxes by feature row.
fn wide_rows(chunks: &[Chunk], f: &FeatureOrder) -> Vec<WideRow> {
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
fn cell_counts(pieces: &[PieceKey]) -> (usize, usize, usize) {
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

struct FeatureOut<'a> {
    rows: &'a mut [FeatureRow],
    parts: &'a mut [PartRow],
    keep: &'a mut [KeepZoom],
    // Empty without ranges.
    first_range: &'a mut [u32],
    ranges: &'a mut [RangeRow],
}

fn gather_features(
    chunks: &[Chunk],
    f: &FeatureOrder,
    classes: &Classes,
    tuple_base: &[u32],
    out: FeatureOut,
) {
    let FeatureOut {
        rows,
        parts,
        keep,
        first_range,
        ranges,
    } = out;
    let n = f.order.len();
    first_range.copy_from_slice(&f.first_range[..first_range.len()]);
    let (rows, closing) = rows.split_at_mut(n);
    closing[0] = FeatureRow {
        id: [0; 2],
        tiebreak: 0,
        fact: 0.0,
        first_part: f.first_part[n],
        class: 0,
        _0: 0,
    };
    let starts: Vec<usize> = (0..n).step_by(GATHER).chain([n]).collect();
    let part_lens = starts
        .windows(2)
        .map(|w| (f.first_part[w[1]] - f.first_part[w[0]]) as usize);
    let any = !ranges.is_empty();
    let range_lens = starts.windows(2).map(|w| {
        let at = |r: usize| f.first_range[r] as usize;
        if any { at(w[1]) - at(w[0]) } else { 0 }
    });
    let row_blocks = rows.par_chunks_mut(GATHER);
    let part_blocks = split_mut(parts, part_lens.clone());
    let keep_blocks = split_mut(keep, part_lens);
    let range_blocks = split_mut(ranges, range_lens);
    row_blocks
        .zip(part_blocks)
        .zip(keep_blocks)
        .zip(range_blocks)
        .zip(f.order.par_chunks(GATHER))
        .zip(f.first_part.par_chunks(GATHER))
        .for_each(|(((((rows, parts), keep), ranges), order), first_part)| {
            let mut out = parts.iter_mut().zip(keep);
            let mut range_out = ranges.iter_mut();
            for ((row, &[c, i]), &first) in rows.iter_mut().zip(order).zip(first_part) {
                let chunk = &chunks[c as usize];
                let d = &chunk.features[i as usize];
                *row = FeatureRow {
                    id: d.id,
                    tiebreak: d.tiebreak,
                    fact: d.fact,
                    first_part: first,
                    class: classes.code(c as usize, d.class),
                    _0: 0,
                };
                for p in &chunk.parts[d.part as usize..(d.part + d.parts) as usize] {
                    let (part, k) = out.next().expect("parts sized by first_part");
                    *part = PartRow {
                        size: p.size,
                        polygon: p.polygon,
                        role: p.role,
                        _0: [0; 3],
                    };
                    *k = p.keep;
                }
                if range_out.len() > 0 {
                    let base = tuple_base[c as usize];
                    for r in &chunk.ranges[d.range as usize..(d.range + d.ranges) as usize] {
                        *range_out.next().expect("ranges sized by first_range") = RangeRow {
                            start: r.start,
                            tuple: base + r.tuple,
                        };
                    }
                }
            }
        });
}

struct PieceOut<'a> {
    pieces: &'a mut [PieceRow],
    bbox: &'a mut [[i16; 4]],
    keep: &'a mut [KeepZoom],
    cell_keys: &'a mut [u64],
    cells: &'a mut [CellRow],
    runs: &'a mut [ClassRun],
    blocks: &'a mut [[i16; 4]],
    block_keep: &'a mut [KeepZoom],
}

// Piece rows, bbox, piece keep, cells, class runs and block rows in one pass; returns the first vertex of every GATHER pieces.
fn walk_pieces(
    chunks: &[Chunk],
    f: &FeatureOrder,
    keys: &[PieceKey],
    out: &mut PieceOut,
) -> Vec<u64> {
    let mut starts = Vec::with_capacity(keys.len().div_ceil(GATHER) + 1);
    let (mut cell, mut run, mut block) = (0usize, 0usize, 0usize);
    let (mut v, mut cell_start, mut cell_v, mut run_start) = (0u64, 0usize, 0u64, 0usize);
    let mut last = None;
    for (j, k) in keys.iter().enumerate() {
        if j % GATHER == 0 {
            starts.push(v);
        }
        let (row, part) = ((k[1] >> 32) as u32, k[1] as u32);
        let [c, i] = f.order[row as usize];
        let chunk = &chunks[c as usize];
        let p = &chunk.pieces[k[2] as u32 as usize];
        let new_cell = last.is_none_or(|h: u64| h >> 17 != k[0] >> 17);
        if new_cell {
            out.cell_keys[cell] = k[0] >> 17;
            out.cells[cell] = CellRow {
                piece: j as u64,
                vertex: v,
                run: run as u32,
                block: block as u32,
            };
            (cell, cell_start, cell_v) = (cell + 1, j, v);
        }
        if new_cell || last.is_none_or(|h| h >> 1 != k[0] >> 1) {
            let at = (j - cell_start) as u32;
            out.runs[run] = ClassRun {
                class: (k[0] >> 1) as u16,
                _0: 0,
                ordinary: at,
                end: at,
            };
            (run, run_start) = (run + 1, j);
        }
        last = Some(k[0]);
        let r = &mut out.runs[run - 1];
        r.end = (j + 1 - cell_start) as u32;
        out.pieces[j] = PieceRow {
            feature: row,
            part,
            offset: p.offset,
            vertex: (v - cell_v) as u32,
            left: p.left,
            right: p.right,
            flags: p.flags,
            corner: p.corner,
            _0: [0; 2],
        };
        out.bbox[j] = p.bbox;
        let first = chunk.features[i as usize].part as usize;
        let own = &chunk.parts[first + part as usize];
        let keep = own.keep.max(chunk.parts[first + own.polygon as usize].keep);
        out.keep[j] = keep;
        if k[0] & 1 == 0 {
            r.ordinary = r.end;
            if (j - run_start) % BLOCK == 0 {
                (out.blocks[block], out.block_keep[block]) = (p.bbox, keep);
                block += 1;
            } else {
                let (b, q) = (&mut out.blocks[block - 1], p.bbox);
                *b = [
                    b[0].min(q[0]),
                    b[1].min(q[1]),
                    b[2].max(q[2]),
                    b[3].max(q[3]),
                ];
                let bk = &mut out.block_keep[block - 1];
                *bk = (*bk).min(keep);
            }
        }
        v += u64::from(p.count);
    }
    out.cells[cell] = CellRow {
        piece: keys.len() as u64,
        vertex: v,
        run: run as u32,
        block: block as u32,
    };
    starts.push(v);
    starts
}

fn copy_vertices(
    chunks: &[Chunk],
    f: &FeatureOrder,
    keys: &[PieceKey],
    starts: &[u64],
    xy: &mut [Pos],
    keep: &mut [KeepZoom],
    along: &mut [u32],
) {
    let lens = starts.windows(2).map(|w| (w[1] - w[0]) as usize);
    let xy_blocks = split_mut(xy, lens.clone());
    let keep_blocks = split_mut(keep, lens.clone());
    let along_blocks = if along.is_empty() {
        lens.map(|_| &mut [][..]).collect()
    } else {
        split_mut(along, lens)
    };
    keys.par_chunks(GATHER)
        .zip(xy_blocks)
        .zip(keep_blocks)
        .zip(along_blocks)
        .for_each(|(((keys, mut xy), mut keep), mut along)| {
            for k in keys {
                let c = f.order[(k[1] >> 32) as usize][0] as usize;
                let chunk = &chunks[c];
                let p = &chunk.pieces[k[2] as u32 as usize];
                let src = p.vertex as usize..(p.vertex + p.count) as usize;
                let (x, rest) = std::mem::take(&mut xy).split_at_mut(p.count as usize);
                x.copy_from_slice(&chunk.xy[src.clone()]);
                xy = rest;
                let (kp, rest) = std::mem::take(&mut keep).split_at_mut(p.count as usize);
                kp.copy_from_slice(&chunk.keep[src.clone()]);
                keep = rest;
                if !along.is_empty() {
                    let (a, rest) = std::mem::take(&mut along).split_at_mut(p.count as usize);
                    a.copy_from_slice(&chunk.along[src]);
                    along = rest;
                }
            }
        });
}

// One chunk's attribute column with the prefix tables a random read needs.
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
struct SrcCols<'a> {
    cols: Vec<SrcCol<'a>>,
    kinds: Vec<AttrKind>,
    chunks: usize,
}

impl<'a> SrcCols<'a> {
    // Columns of the given kinds, one set per source in order.
    fn new(kinds: &[AttrKind], sources: impl Iterator<Item = &'a [AttrColumn]>) -> SrcCols<'a> {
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

    // The column's stored size: the chunks' values less those of dropped copies.
    fn size(&self, a: usize, dropped: &[[u32; 2]]) -> Result<AttrSize> {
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
            return Err(IngestError::Source(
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

    fn gather(&self, a: usize, order: &[[u32; 2]], out: AttrMut) {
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
