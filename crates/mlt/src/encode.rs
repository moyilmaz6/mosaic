use kiln_core::GridXY;

use crate::{AttrView, Geometry, LayerView, Lines, OutType, Polygons};

const LAYER_TAG: u8 = 0x01;

const COL_LONG_ID: u8 = 0x02;
const COL_GEOMETRY: u8 = 0x04;
const COL_BOOL: u8 = 0x0B;
const COL_I32: u8 = 0x11;
const COL_I64: u8 = 0x15;
const COL_F64: u8 = 0x1B;
const COL_STR: u8 = 0x1D;

const PRESENT: u8 = 0x00;
const DATA: u8 = 0x10;
const DICT_DATA: u8 = 0x11;
const PLAIN_LENGTHS: u8 = 0x30;
const VERTEX: u8 = 0x13;
const STRING_CODES: u8 = 0x22;
const GEOMETRIES: u8 = 0x31;
const PARTS: u8 = 0x32;
const RINGS: u8 = 0x33;
const DICT_LENGTHS: u8 = 0x36;

const RAW: u8 = 0x00;
const VARINT: u8 = 0x02;
const COMPONENTWISE_DELTA: u8 = 0x42;
const RLE_VARINT: u8 = 0x62;
const BYTE_RLE: u8 = 0x60;

const POINT: u32 = 0;
const LINE_STRING: u32 = 1;
const POLYGON: u32 = 2;
const MULTI_LINE_STRING: u32 = 4;
const MULTI_POLYGON: u32 = 5;

const UNSET: u32 = u32::MAX;

// Kind, encoding and the two counts of one stream header, roughly.
const STREAM_HEADER: usize = 5;

// One thread's buffers for `encode_layer`; cleared, never freed.
#[derive(Default)]
pub struct EncodeScratch {
    body: Vec<u8>,
    buf: Vec<u8>,
    ints: [Vec<u32>; 4],
    bits: Bits,
    wide: Vec<u64>,
    recode: Vec<u32>,
    entries: Vec<u32>,
}

#[derive(Default)]
struct Bits {
    packed: Vec<u8>,
    rle: Vec<u8>,
}

// Appends one MLT v1 layer frame, its length first; each stream takes its smaller encoding, dictionaries in first-use order.
pub fn encode_layer(v: &LayerView<'_>, s: &mut EncodeScratch, out: &mut Vec<u8>) {
    let EncodeScratch {
        body,
        buf,
        ints,
        bits,
        wide,
        recode,
        entries,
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
            OutType::F64 => COL_F64,
            OutType::Str => COL_STR,
        };
        body.push(nullable - u8::from(full(v.order, a)));
        string(body, a.name.as_bytes());
    }
    if let Some(ids) = v.ids {
        wide.clear();
        wide.extend(v.order.iter().map(|&f| ids[f as usize]));
        int_stream(body, buf, DATA, wide);
    }
    match v.geometry {
        Geometry::Polygons(p) => polygon_geometry(v.order, &p, body, buf, ints),
        Geometry::Points(xy) => point_geometry(v.order, xy, body, buf, ints),
        Geometry::Lines(l) => line_geometry(v.order, &l, body, buf, ints),
    }
    for a in v.attrs.iter().filter(|a| shown(a)) {
        let [codes, ..] = ints;
        let strs = Strs {
            recode,
            entries,
            codes,
        };
        property(v.order, a, body, buf, (bits, wide), strs);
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

// An integer column whose values in the unit all fit 32 bits is typed INT_32; its zigzag varints
// are the same bytes either way.
fn narrow(order: &[u32], a: &AttrView<'_>) -> bool {
    order
        .iter()
        .filter(|&&f| bit(a.present, f))
        .all(|&f| i32::try_from(a.values[f as usize] as i64).is_ok())
}

// Every feature a point: one RLE type stream and the vertices in order.
fn point_geometry(
    order: &[u32],
    xy: &[GridXY],
    out: &mut Vec<u8>,
    buf: &mut Vec<u8>,
    ints: &mut [Vec<u32>; 4],
) {
    let types = &mut ints[0];
    types.clear();
    types.resize(order.len(), POINT);
    varint(out, 2);
    int_stream(out, buf, DATA, types);
    buf.clear();
    let (mut px, mut py) = (0i32, 0i32);
    for &f in order {
        let q = xy[f as usize];
        varint(buf, u64::from(zigzag32(q.x.wrapping_sub(px))));
        varint(buf, u64::from(zigzag32(q.y.wrapping_sub(py))));
        (px, py) = (q.x, q.y);
    }
    stream(out, VERTEX, COMPONENTWISE_DELTA, 2 * order.len(), None, buf);
}

fn polygon_geometry(
    order: &[u32],
    g: &Polygons<'_>,
    out: &mut Vec<u8>,
    buf: &mut Vec<u8>,
    ints: &mut [Vec<u32>; 4],
) {
    let [types, geometries, parts, rings] = ints;
    for s in [&mut *types, &mut *geometries, &mut *parts, &mut *rings] {
        s.clear();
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
    int_stream(out, buf, DATA, types);
    for (kind, values) in lengths {
        if !values.is_empty() {
            int_stream(out, buf, kind, values);
        }
    }

    buf.clear();
    let (mut px, mut py, mut count) = (0i32, 0i32, 0usize);
    for &f in order {
        for p in features[f as usize].clone() {
            for r in polygons[p as usize].clone() {
                let r = ring_ends[r as usize].clone();
                for q in &xy[r.start as usize..r.end as usize] {
                    varint(buf, u64::from(zigzag32(q.x.wrapping_sub(px))));
                    varint(buf, u64::from(zigzag32(q.y.wrapping_sub(py))));
                    (px, py) = (q.x, q.y);
                    count += 1;
                }
            }
        }
    }
    stream(out, VERTEX, COMPONENTWISE_DELTA, 2 * count, None, buf);
}

// Types, line counts of multi-lines, vertex counts per line (the parts stream), then the vertices.
fn line_geometry(
    order: &[u32],
    g: &Lines<'_>,
    out: &mut Vec<u8>,
    buf: &mut Vec<u8>,
    ints: &mut [Vec<u32>; 4],
) {
    let [types, geometries, parts, _] = ints;
    for s in [&mut *types, &mut *geometries, &mut *parts] {
        s.clear();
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
    int_stream(out, buf, DATA, types);
    for (kind, values) in lengths {
        if !values.is_empty() {
            int_stream(out, buf, kind, values);
        }
    }

    buf.clear();
    let (mut px, mut py, mut count) = (0i32, 0i32, 0usize);
    for &f in order {
        for l in features[f as usize].clone() {
            let l = lines[l as usize].clone();
            for q in &xy[l.start as usize..l.end as usize] {
                varint(buf, u64::from(zigzag32(q.x.wrapping_sub(px))));
                varint(buf, u64::from(zigzag32(q.y.wrapping_sub(py))));
                (px, py) = (q.x, q.y);
                count += 1;
            }
        }
    }
    stream(out, VERTEX, COMPONENTWISE_DELTA, 2 * count, None, buf);
}

struct Strs<'s> {
    recode: &'s mut Vec<u32>,
    entries: &'s mut Vec<u32>,
    codes: &'s mut Vec<u32>,
}

fn property(
    order: &[u32],
    a: &AttrView<'_>,
    out: &mut Vec<u8>,
    buf: &mut Vec<u8>,
    (b, wide): (&mut Bits, &mut Vec<u64>),
    s: Strs<'_>,
) {
    let Strs {
        recode,
        entries,
        codes,
    } = s;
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
        OutType::I64 => {
            presence(out);
            wide.clear();
            wide.extend(values().map(|x| zigzag64(x as i64)));
            int_stream(out, buf, DATA, wide);
        }
        OutType::F64 => {
            presence(out);
            buf.clear();
            let mut count = 0;
            for x in values() {
                buf.extend_from_slice(&f64::from_bits(x).to_le_bytes());
                count += 1;
            }
            stream(out, DATA, RAW, count, None, buf);
        }
        OutType::Str => {
            recode.clear();
            recode.resize(a.dict.len(), UNSET);
            entries.clear();
            codes.clear();
            let len = |e: u64| a.dict[e as usize].len();
            let (mut plain, mut dict) = (0, 0);
            for x in values() {
                let slot = &mut recode[x as usize];
                if *slot == UNSET {
                    *slot = entries.len() as u32;
                    entries.push(x as u32);
                    dict += vlen(len(x) as u64) + len(x);
                }
                codes.push(*slot);
                dict += vlen(u64::from(*slot));
                plain += vlen(len(x) as u64) + len(x);
            }
            let as_dictionary = dict + STREAM_HEADER < plain;
            varint(out, u64::from(!full) + if as_dictionary { 3 } else { 2 });
            presence(out);
            if as_dictionary {
                wide.clear();
                wide.extend(entries.iter().map(|&e| len(u64::from(e)) as u64));
                int_stream(out, buf, DICT_LENGTHS, wide);
                int_stream(out, buf, STRING_CODES, codes);
                buf.clear();
                for &e in entries.iter() {
                    let r = a.dict[e as usize].clone();
                    buf.extend_from_slice(&a.bytes[r.start as usize..r.end as usize]);
                }
                stream(out, DICT_DATA, RAW, buf.len(), None, buf);
            } else {
                wide.clear();
                wide.extend(values().map(|x| len(x) as u64));
                int_stream(out, buf, PLAIN_LENGTHS, wide);
                buf.clear();
                for x in values() {
                    let r = a.dict[x as usize].clone();
                    buf.extend_from_slice(&a.bytes[r.start as usize..r.end as usize]);
                }
                stream(out, DATA, RAW, buf.len(), None, buf);
            }
        }
    }
}

// Plain varints or run-length, whichever is smaller. Run-length streams hold the run lengths first,
// then the values; the header counts both halves.
fn int_stream<T: Copy + Eq + Into<u64>>(
    out: &mut Vec<u8>,
    buf: &mut Vec<u8>,
    kind: u8,
    values: &[T],
) {
    buf.clear();
    let runs = || values.chunk_by(|a, b| a == b);
    let run_count = runs().count();
    let plain: usize = values.iter().map(|&v| vlen(v.into())).sum();
    let rle: usize = runs()
        .map(|r| vlen(r.len() as u64) + vlen(r[0].into()))
        .sum();
    let header = |count: usize, bytes: usize| vlen(count as u64) + vlen(bytes as u64);
    let rle_extra = vlen(run_count as u64) + vlen(values.len() as u64);
    if header(2 * run_count, rle) + rle_extra + rle >= header(values.len(), plain) + plain {
        for &v in values {
            varint(buf, v.into());
        }
        stream(out, kind, VARINT, values.len(), None, buf);
        return;
    }
    for run in runs() {
        varint(buf, run.len() as u64);
    }
    for run in runs() {
        varint(buf, run[0].into());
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
