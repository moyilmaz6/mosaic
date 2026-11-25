use kiln_core::GridXY;

use crate::fsst::Fsst;
use crate::pfor::Pfor;
use crate::{AttrView, Geometry, LayerView, Lines, OutType, Polygons};

const LAYER_TAG: u8 = 0x01;

const COL_LONG_ID: u8 = 0x02;
const COL_GEOMETRY: u8 = 0x04;
const COL_BOOL: u8 = 0x0B;
const COL_I32: u8 = 0x11;
const COL_I64: u8 = 0x15;
const COL_F32: u8 = 0x19;
const COL_F64: u8 = 0x1B;
const COL_STR: u8 = 0x1D;

const PRESENT: u8 = 0x00;
const DATA: u8 = 0x10;
const DICT_DATA: u8 = 0x11;
const FSST_TABLE: u8 = 0x15;
const PLAIN_LENGTHS: u8 = 0x30;
const VERTEX: u8 = 0x13;
const STRING_CODES: u8 = 0x22;
const GEOMETRIES: u8 = 0x31;
const PARTS: u8 = 0x32;
const RINGS: u8 = 0x33;
const SYMBOL_LENGTHS: u8 = 0x35;
const DICT_LENGTHS: u8 = 0x36;

const RAW: u8 = 0x00;
const FASTPFOR: u8 = 0x01;
const VARINT: u8 = 0x02;
const COMPONENTWISE_DELTA_PFOR: u8 = 0x41;
const COMPONENTWISE_DELTA: u8 = 0x42;
const RLE_FASTPFOR: u8 = 0x61;
const RLE_VARINT: u8 = 0x62;
const BYTE_RLE: u8 = 0x60;

const POINT: u32 = 0;
const LINE_STRING: u32 = 1;
const POLYGON: u32 = 2;
const MULTI_LINE_STRING: u32 = 4;
const MULTI_POLYGON: u32 = 5;

const UNSET: u32 = u32::MAX;

// FastPFOR packs blocks of this many values; below it the stream is all VariableByte tail.
const PFOR_BLOCK: usize = 256;

// One thread's buffers for `encode_layer`; cleared, never freed.
#[derive(Default)]
pub struct EncodeScratch {
    body: Vec<u8>,
    ints: [Vec<u32>; 4],
    bits: Bits,
    wide: Vec<u64>,
    recode: Vec<u32>,
    entries: Vec<u32>,
    lens: Vec<u32>,
    layouts: [Vec<u8>; 3],
    fsst: Fsst,
    deltas: Vec<u32>,
    streams: Streams,
}

// What every integer stream encodes through: the payload, FastPFOR, and run lengths then run values.
#[derive(Default)]
struct Streams {
    buf: Vec<u8>,
    pfor: Pfor,
    runs: Vec<u32>,
}

#[derive(Default)]
struct Bits {
    packed: Vec<u8>,
    rle: Vec<u8>,
}

// Appends one MLT v1 layer frame, its length first; each stream takes its smallest encoding, dictionaries in first-use order.
pub fn encode_layer(v: &LayerView<'_>, s: &mut EncodeScratch, out: &mut Vec<u8>) {
    let EncodeScratch {
        body,
        ints,
        bits,
        wide,
        recode,
        entries,
        lens,
        layouts,
        fsst,
        deltas,
        streams,
    } = s;
    debug_assert!(!v.name.is_empty(), "MLT layer names are non-empty");
    body.clear();
    let shown = |a: &AttrView<'_>| v.order.iter().any(|&f| bit(a.present, f));
    body.push(LAYER_TAG);
    string(body, v.name.as_bytes());
    varint(body, u64::from(v.extent));
    let id_columns = u64::from(v.ids.is_some());
    varint(
        body,
        id_columns + 1 + v.attrs.iter().filter(|a| shown(a)).count() as u64,
    );
    if v.ids.is_some() {
        body.push(COL_LONG_ID);
    }
    body.push(COL_GEOMETRY);
    for a in v.attrs.iter().filter(|a| shown(a)) {
        let nullable = match a.ty {
            OutType::Bool => COL_BOOL,
            OutType::I64 if narrow(v.order, a) => COL_I32,
            OutType::I64 => COL_I64,
            OutType::F32 => COL_F32,
            OutType::F64 => COL_F64,
            OutType::Str => COL_STR,
        };
        body.push(nullable - u8::from(full(v.order, a)));
        string(body, a.name.as_bytes());
    }
    if let Some(ids) = v.ids {
        wide.clear();
        wide.extend(v.order.iter().map(|&f| ids[f as usize]));
        long_stream(body, &mut streams.buf, DATA, wide);
    }
    match v.geometry {
        Geometry::Polygons(p) => polygon_geometry(v.order, &p, body, ints, deltas, streams),
        Geometry::Points(xy) => point_geometry(v.order, xy, body, ints, deltas, streams),
        Geometry::Lines(l) => line_geometry(v.order, &l, body, ints, deltas, streams),
    }
    for a in v.attrs.iter().filter(|a| shown(a)) {
        let [codes, ..] = ints;
        let strs = Strs {
            recode,
            entries,
            codes,
            lens,
            layouts,
            fsst,
        };
        property(v.order, a, body, (bits, wide), strs, streams);
    }
    varint(out, body.len() as u64);
    out.extend_from_slice(body);
}

#[inline]
fn bit(bits: &[u64], i: u32) -> bool {
    bits[(i >> 6) as usize] >> (i & 63) & 1 != 0
}

// Every feature in the unit has a value, so the column needs no present stream.
fn full(order: &[u32], a: &AttrView<'_>) -> bool {
    order.iter().all(|&f| bit(a.present, f))
}

// An integer column whose values in the unit all fit 32 bits is typed INT_32.
fn narrow(order: &[u32], a: &AttrView<'_>) -> bool {
    order
        .iter()
        .filter(|&&f| bit(a.present, f))
        .all(|&f| i32::try_from(a.values[f as usize] as i64).is_ok())
}

// The zigzag componentwise deltas of `xy`, carried on from the last vertex pushed.
fn push_deltas(deltas: &mut Vec<u32>, last: &mut GridXY, xy: &[GridXY]) {
    for q in xy {
        deltas.push(zigzag32(q.x.wrapping_sub(last.x)));
        deltas.push(zigzag32(q.y.wrapping_sub(last.y)));
        *last = *q;
    }
}

// Every feature a point: one RLE type stream and the vertices in order.
fn point_geometry(
    order: &[u32],
    xy: &[GridXY],
    out: &mut Vec<u8>,
    ints: &mut [Vec<u32>; 4],
    deltas: &mut Vec<u32>,
    s: &mut Streams,
) {
    let types = &mut ints[0];
    types.clear();
    types.resize(order.len(), POINT);
    varint(out, 2);
    int_stream(out, s, DATA, types);
    deltas.clear();
    let mut last = GridXY { x: 0, y: 0 };
    for &f in order {
        push_deltas(deltas, &mut last, std::slice::from_ref(&xy[f as usize]));
    }
    vertex_stream(out, s, deltas);
}

fn polygon_geometry(
    order: &[u32],
    g: &Polygons<'_>,
    out: &mut Vec<u8>,
    ints: &mut [Vec<u32>; 4],
    deltas: &mut Vec<u32>,
    s: &mut Streams,
) {
    let [types, geometries, parts, rings] = ints;
    for v in [&mut *types, &mut *geometries, &mut *parts, &mut *rings] {
        v.clear();
    }
    let Polygons {
        features,
        polygons,
        rings: ring_ends,
        xy,
    } = *g;
    for &f in order {
        let polygons_of = features[f as usize].clone();
        let n = polygons_of.len() as u32;
        types.push(if n == 1 { POLYGON } else { MULTI_POLYGON });
        if n != 1 {
            geometries.push(n);
        }
        for p in polygons_of {
            let rs = polygons[p as usize].clone();
            parts.push(rs.len() as u32);
            rings.extend(rs.map(|r| ring_ends[r as usize].len() as u32));
        }
    }
    let lengths = [
        (GEOMETRIES, &*geometries),
        (PARTS, &*parts),
        (RINGS, &*rings),
    ];
    let present = lengths.iter().filter(|(_, v)| !v.is_empty()).count();
    varint(out, 2 + present as u64);
    int_stream(out, s, DATA, types);
    for (kind, values) in lengths {
        if !values.is_empty() {
            int_stream(out, s, kind, values);
        }
    }

    deltas.clear();
    let mut last = GridXY { x: 0, y: 0 };
    for &f in order {
        for p in features[f as usize].clone() {
            for r in polygons[p as usize].clone() {
                let r = ring_ends[r as usize].clone();
                push_deltas(deltas, &mut last, &xy[r.start as usize..r.end as usize]);
            }
        }
    }
    vertex_stream(out, s, deltas);
}

// Types, line counts of multi-lines, vertex counts per line (the parts stream), then the vertices.
fn line_geometry(
    order: &[u32],
    g: &Lines<'_>,
    out: &mut Vec<u8>,
    ints: &mut [Vec<u32>; 4],
    deltas: &mut Vec<u32>,
    s: &mut Streams,
) {
    let [types, geometries, parts, _] = ints;
    for v in [&mut *types, &mut *geometries, &mut *parts] {
        v.clear();
    }
    let Lines {
        features,
        lines,
        xy,
    } = *g;
    for &f in order {
        let lines_of = features[f as usize].clone();
        let n = lines_of.len() as u32;
        types.push(if n == 1 {
            LINE_STRING
        } else {
            MULTI_LINE_STRING
        });
        if n != 1 {
            geometries.push(n);
        }
        parts.extend(lines_of.map(|l| lines[l as usize].len() as u32));
    }
    let lengths = [(GEOMETRIES, &*geometries), (PARTS, &*parts)];
    let present = lengths.iter().filter(|(_, v)| !v.is_empty()).count();
    varint(out, 2 + present as u64);
    int_stream(out, s, DATA, types);
    for (kind, values) in lengths {
        if !values.is_empty() {
            int_stream(out, s, kind, values);
        }
    }

    deltas.clear();
    let mut last = GridXY { x: 0, y: 0 };
    for &f in order {
        for l in features[f as usize].clone() {
            let l = lines[l as usize].clone();
            push_deltas(deltas, &mut last, &xy[l.start as usize..l.end as usize]);
        }
    }
    vertex_stream(out, s, deltas);
}

struct Strs<'s> {
    recode: &'s mut Vec<u32>,
    entries: &'s mut Vec<u32>,
    codes: &'s mut Vec<u32>,
    lens: &'s mut Vec<u32>,
    layouts: &'s mut [Vec<u8>; 3],
    fsst: &'s mut Fsst,
}

fn property(
    order: &[u32],
    a: &AttrView<'_>,
    out: &mut Vec<u8>,
    (b, wide): (&mut Bits, &mut Vec<u64>),
    strs: Strs<'_>,
    s: &mut Streams,
) {
    let Strs {
        recode,
        entries,
        codes,
        lens,
        layouts,
        fsst,
    } = strs;
    let present = |f: &&u32| bit(a.present, **f);
    let values = || order.iter().filter(present).map(|&f| a.values[f as usize]);
    let full = full(order, a);
    let mut presence = |out: &mut Vec<u8>| {
        if !full {
            bits(out, PRESENT, order.iter().map(|&f| bit(a.present, f)), b);
        }
    };
    match a.ty {
        OutType::Bool => {
            presence(out);
            bits(out, DATA, values().map(|x| x != 0), b);
        }
        OutType::I64 if narrow(order, a) => {
            presence(out);
            lens.clear();
            lens.extend(values().map(|x| zigzag32(x as i64 as i32)));
            int_stream(out, s, DATA, lens);
        }
        OutType::I64 => {
            presence(out);
            wide.clear();
            wide.extend(values().map(|x| zigzag64(x as i64)));
            long_stream(out, &mut s.buf, DATA, wide);
        }
        OutType::F64 | OutType::F32 => {
            presence(out);
            let buf = &mut s.buf;
            buf.clear();
            let mut count = 0;
            for x in values().map(f64::from_bits) {
                match a.ty {
                    OutType::F32 => buf.extend_from_slice(&(x as f32).to_le_bytes()),
                    _ => buf.extend_from_slice(&x.to_le_bytes()),
                }
                count += 1;
            }
            stream(out, DATA, RAW, count, None, buf);
        }
        OutType::Str => {
            recode.clear();
            recode.resize(a.dict.len(), UNSET);
            entries.clear();
            codes.clear();
            for x in values() {
                let slot = &mut recode[x as usize];
                if *slot == UNSET {
                    *slot = entries.len() as u32;
                    entries.push(x as u32);
                }
                codes.push(*slot);
            }
            let text = |e: u64| {
                let r = a.dict[e as usize].clone();
                &a.bytes[r.start as usize..r.end as usize]
            };
            let [plain, dict, compressed] = &mut *layouts;

            plain.clear();
            lens.clear();
            lens.extend(values().map(|x| text(x).len() as u32));
            int_stream(plain, s, PLAIN_LENGTHS, lens);
            s.buf.clear();
            for x in values() {
                s.buf.extend_from_slice(text(x));
            }
            stream(plain, DATA, RAW, s.buf.len(), None, &s.buf);

            dict.clear();
            lens.clear();
            lens.extend(entries.iter().map(|&e| text(e.into()).len() as u32));
            int_stream(dict, s, DICT_LENGTHS, lens);
            let lengths_end = dict.len();
            int_stream(dict, s, STRING_CODES, codes);
            let codes_at = lengths_end..dict.len();
            s.buf.clear();
            for &e in entries.iter() {
                s.buf.extend_from_slice(text(e.into()));
            }
            let corpus = s.buf.len();
            stream(dict, DICT_DATA, RAW, corpus, None, &s.buf);

            compressed.clear();
            let trained = corpus > 0 && corpus - corpus.div_ceil(8) > 10;
            if trained {
                fsst.build(a.bytes, entries.iter().map(|&e| a.dict[e as usize].clone()));
                lens.clear();
                lens.extend(fsst.symbol_lens().iter().map(|&l| u32::from(l)));
                int_stream(compressed, s, SYMBOL_LENGTHS, lens);
                s.buf.clear();
                s.buf.extend(fsst.symbol_bytes());
                stream(compressed, FSST_TABLE, RAW, lens.len(), None, &s.buf);
                compressed.extend_from_slice(&dict[..lengths_end]);
                stream(
                    compressed,
                    DICT_DATA,
                    RAW,
                    entries.len(),
                    None,
                    fsst.corpus(),
                );
                compressed.extend_from_slice(&dict[codes_at]);
            }

            let sizes = [
                plain.len(),
                dict.len(),
                if trained {
                    compressed.len()
                } else {
                    usize::MAX
                },
            ];
            let best = (0..3).min_by_key(|&i| sizes[i]).unwrap_or(0);
            varint(out, u64::from(!full) + [2, 3, 5][best]);
            presence(out);
            out.extend_from_slice(&layouts[best]);
        }
    }
}

// The smallest of {plain, run-length} × {varint, FastPFOR}, ties in that order. Run-length streams
// hold the run lengths first, then the values; the header counts both halves.
fn int_stream(out: &mut Vec<u8>, s: &mut Streams, kind: u8, values: &[u32]) {
    let Streams { buf, pfor, runs } = s;
    let n = values.len();
    let chunks = || values.chunk_by(|a, b| a == b);
    let run_count = chunks().count();
    let plain: usize = values.iter().map(|&v| vlen(v.into())).sum();
    let rle: usize = chunks()
        .map(|r| vlen(r.len() as u64) + vlen(r[0].into()))
        .sum();
    let rle_counts = vlen(run_count as u64) + vlen(n as u64);
    let mut best = (header(n, plain) + plain, VARINT);
    let size = header(2 * run_count, rle) + rle_counts + rle;
    if size < best.0 {
        best = (size, RLE_VARINT);
    }
    if n >= PFOR_BLOCK {
        let words = pfor.encode(values);
        let size = header(n, 4 * words.len()) + 4 * words.len();
        if size < best.0 {
            best = (size, FASTPFOR);
            big_endian(buf, words);
        }
    }
    if 2 * run_count >= PFOR_BLOCK {
        runs.clear();
        runs.extend(chunks().map(|r| r.len() as u32));
        runs.extend(chunks().map(|r| r[0]));
        let words = pfor.encode(runs);
        let size = header(2 * run_count, 4 * words.len()) + rle_counts + 4 * words.len();
        if size < best.0 {
            best = (size, RLE_FASTPFOR);
            big_endian(buf, words);
        }
    }
    let counts = Some((run_count, n));
    match best.1 {
        VARINT => {
            buf.clear();
            for &v in values {
                varint(buf, v.into());
            }
            stream(out, kind, VARINT, n, None, buf);
        }
        RLE_VARINT => {
            buf.clear();
            for r in chunks() {
                varint(buf, r.len() as u64);
            }
            for r in chunks() {
                varint(buf, r[0].into());
            }
            stream(out, kind, RLE_VARINT, 2 * run_count, counts, buf);
        }
        FASTPFOR => stream(out, kind, FASTPFOR, n, None, buf),
        _ => stream(out, kind, RLE_FASTPFOR, 2 * run_count, counts, buf),
    }
}

// Vertex deltas as varints or FastPFOR, ties varint; two values per vertex.
fn vertex_stream(out: &mut Vec<u8>, s: &mut Streams, deltas: &[u32]) {
    let Streams { buf, pfor, .. } = s;
    let n = deltas.len();
    let plain: usize = deltas.iter().map(|&v| vlen(v.into())).sum();
    if n >= PFOR_BLOCK {
        let words = pfor.encode(deltas);
        if header(n, 4 * words.len()) + 4 * words.len() < header(n, plain) + plain {
            big_endian(buf, words);
            stream(out, VERTEX, COMPONENTWISE_DELTA_PFOR, n, None, buf);
            return;
        }
    }
    buf.clear();
    for &v in deltas {
        varint(buf, v.into());
    }
    stream(out, VERTEX, COMPONENTWISE_DELTA, n, None, buf);
}

// Plain varints or run-length, whichever is smaller: 64-bit streams take no FastPFOR.
fn long_stream(out: &mut Vec<u8>, buf: &mut Vec<u8>, kind: u8, values: &[u64]) {
    buf.clear();
    let runs = || values.chunk_by(|a, b| a == b);
    let run_count = runs().count();
    let plain: usize = values.iter().map(|&v| vlen(v)).sum();
    let rle: usize = runs().map(|r| vlen(r.len() as u64) + vlen(r[0])).sum();
    let rle_extra = vlen(run_count as u64) + vlen(values.len() as u64);
    if header(2 * run_count, rle) + rle_extra + rle >= header(values.len(), plain) + plain {
        for &v in values {
            varint(buf, v);
        }
        stream(out, kind, VARINT, values.len(), None, buf);
        return;
    }
    for run in runs() {
        varint(buf, run.len() as u64);
    }
    for run in runs() {
        varint(buf, run[0]);
    }
    stream(
        out,
        kind,
        RLE_VARINT,
        2 * run_count,
        Some((run_count, values.len())),
        buf,
    );
}

// The size of a stream header with these counts, RLE counts aside.
fn header(num_values: usize, bytes: usize) -> usize {
    2 + vlen(num_values as u64) + vlen(bytes as u64)
}

fn big_endian(buf: &mut Vec<u8>, words: &[u32]) {
    buf.clear();
    buf.extend(words.iter().flat_map(|w| w.to_be_bytes()));
}

fn bits(out: &mut Vec<u8>, kind: u8, bits: impl Iterator<Item = bool>, b: &mut Bits) {
    let Bits { packed, rle } = b;
    packed.clear();
    let mut count = 0;
    for bit in bits {
        if count % 8 == 0 {
            packed.push(0);
        }
        if let Some(last) = packed.last_mut() {
            *last |= u8::from(bit) << (count % 8);
        }
        count += 1;
    }
    rle.clear();
    byte_rle(packed, rle);
    stream(out, kind, BYTE_RLE, count, None, rle);
}

// ORC byte RLE: runs of 3..=130 equal bytes, literal groups of 1..=128.
fn byte_rle(data: &[u8], out: &mut Vec<u8>) {
    let is_run =
        |i: usize| data.get(i + 2).is_some() && data[i] == data[i + 1] && data[i] == data[i + 2];
    let mut i = 0;
    while i < data.len() {
        if is_run(i) {
            let len = data[i..]
                .iter()
                .take(130)
                .take_while(|&&b| b == data[i])
                .count();
            out.push((len - 3) as u8);
            out.push(data[i]);
            i += len;
        } else {
            let start = i;
            while i < data.len() && i - start < 128 && !is_run(i) {
                i += 1;
            }
            out.push((256 - (i - start)) as u8);
            out.extend_from_slice(&data[start..i]);
        }
    }
}

fn stream(
    out: &mut Vec<u8>,
    kind: u8,
    encoding: u8,
    num_values: usize,
    rle: Option<(usize, usize)>,
    payload: &[u8],
) {
    out.push(kind);
    out.push(encoding);
    varint(out, num_values as u64);
    varint(out, payload.len() as u64);
    if let Some((runs, expanded)) = rle {
        varint(out, runs as u64);
        varint(out, expanded as u64);
    }
    out.extend_from_slice(payload);
}

fn vlen(v: u64) -> usize {
    (64 - (v | 1).leading_zeros() as usize).div_ceil(7)
}

fn string(out: &mut Vec<u8>, s: &[u8]) {
    varint(out, s.len() as u64);
    out.extend_from_slice(s);
}

fn varint(out: &mut Vec<u8>, mut v: u64) {
    while v >= 0x80 {
        out.push(v as u8 | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

fn zigzag32(v: i32) -> u32 {
    ((v << 1) ^ (v >> 31)) as u32
}

fn zigzag64(v: i64) -> u64 {
    ((v << 1) ^ (v >> 63)) as u64
}
