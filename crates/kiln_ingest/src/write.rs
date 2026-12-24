use kiln_core::{Counter, Counts, DatasetId, KeepZoom, Pos};
use kiln_settings::AttrKind;
use kiln_store::{
    BLOCK, CellRow, ClassRun, FeatureRow, InteriorRow, KeepBuf, PartRow, PieceRow, RangeRow,
    ShardBuf, ShardEntry, ShardMut, ShardSizes, StoreBuilder, section,
};
use rayon::prelude::*;

use crate::chunk::{AttrColumn, Chunk};
use crate::{Result, check};

mod attributes;
mod classes;
mod order;

use attributes::SrcCols;
pub(crate) use classes::{Classes, class_keys};
use order::{FeatureOrder, PieceKey, cell_counts, piece_order, wide_rows};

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

pub(crate) struct Columns<'a> {
    pub attrs: &'a [AttrKind],
    pub tuples: &'a [AttrKind],
}

pub(crate) fn write_shard(
    builder: &StoreBuilder,
    ds: DatasetId,
    columns: Columns,
    name: &str,
    chunks: &[Chunk],
    verify: bool,
    want: &[[u32; 2]],
) -> Result<Written> {
    let Columns { attrs, tuples } = columns;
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

fn split_mut<T>(mut s: &mut [T], lens: impl Iterator<Item = usize>) -> Vec<&mut [T]> {
    lens.map(|n| {
        let (a, b) = std::mem::take(&mut s).split_at_mut(n);
        s = b;
        a
    })
    .collect()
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

// Returns the first vertex of every GATHER pieces.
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
