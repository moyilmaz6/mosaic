use std::collections::HashMap;

use kiln_core::GeomKind;

use crate::{AttrColumn, AttrValues, LayerColumns};

const LAYER_TAG: u8 = 0x01;

const COL_GEOMETRY: u8 = 0x04;
const COL_BOOL: u8 = 0x0B;
const COL_I64: u8 = 0x15;
const COL_F64: u8 = 0x1B;
const COL_STR: u8 = 0x1D;

const PRESENT: u8 = 0x00;
const DATA: u8 = 0x10;
const DICT_DATA: u8 = 0x11;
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

// Appends one MLT v1 layer frame; fixed encodings, dictionaries in first-use order.
pub fn encode_layer(cols: &LayerColumns, out: &mut Vec<u8>) {
    let start = out.len();
    let mut buf = Vec::new();

    out.push(LAYER_TAG);
    string(out, &cols.name);
    varint(out, u64::from(cols.extent));
    varint(out, 1 + cols.attrs.len() as u64);
    out.push(COL_GEOMETRY);
    for attr in &cols.attrs {
        out.push(column_type(&attr.values));
        string(out, &attr.name);
    }

    geometry(cols, out, &mut buf);
    for attr in &cols.attrs {
        property(attr, out, &mut buf);
    }

    let mut prefix = Vec::with_capacity(5);
    varint(&mut prefix, (out.len() - start) as u64);
    out.splice(start..start, prefix);
}

fn column_type(values: &AttrValues) -> u8 {
    match values {
        AttrValues::Bool(_) => COL_BOOL,
        AttrValues::I64(_) => COL_I64,
        AttrValues::F64(_) => COL_F64,
        AttrValues::Str(_) => COL_STR,
    }
}

fn geometry(cols: &LayerColumns, out: &mut Vec<u8>, buf: &mut Vec<u8>) {
    let diffs = |offsets: &[u32]| -> Vec<u32> { offsets.windows(2).map(|w| w[1] - w[0]).collect() };
    let single_or_multi = |single, multi| -> Vec<u32> {
        diffs(&cols.geom_offsets)
            .into_iter()
            .map(|n| if n == 1 { single } else { multi })
            .collect()
    };
    let multi_counts = || -> Vec<u32> {
        diffs(&cols.geom_offsets)
            .into_iter()
            .filter(|&n| n != 1)
            .collect()
    };
    let (types, geometries, parts, rings) = match cols.kind {
        GeomKind::Point => (vec![POINT; cols.xy.len()], vec![], vec![], vec![]),
        GeomKind::Line => (
            single_or_multi(LINE_STRING, MULTI_LINE_STRING),
            multi_counts(),
            diffs(&cols.ring_offsets),
            vec![],
        ),
        GeomKind::Polygon => (
            single_or_multi(POLYGON, MULTI_POLYGON),
            multi_counts(),
            diffs(&cols.part_offsets),
            diffs(&cols.ring_offsets),
        ),
    };

    let lengths = [(GEOMETRIES, &geometries), (PARTS, &parts), (RINGS, &rings)];
    let present = lengths.iter().filter(|(_, v)| !v.is_empty()).count();
    varint(out, 2 + present as u64);

    int_stream(out, buf, DATA, &types, true);
    for (kind, values) in lengths {
        if !values.is_empty() {
            int_stream(out, buf, kind, values, kind != RINGS);
        }
    }

    buf.clear();
    let (mut px, mut py) = (0i32, 0i32);
    for &[x, y] in &cols.xy {
        varint(buf, u64::from(zigzag32(x.wrapping_sub(px))));
        varint(buf, u64::from(zigzag32(y.wrapping_sub(py))));
        (px, py) = (x, y);
    }
    stream(
        out,
        VERTEX,
        COMPONENTWISE_DELTA,
        2 * cols.xy.len(),
        None,
        buf,
    );
}

fn property(attr: &AttrColumn, out: &mut Vec<u8>, buf: &mut Vec<u8>) {
    match &attr.values {
        AttrValues::Bool(v) => {
            bits(out, PRESENT, v.iter().map(Option::is_some));
            bits(out, DATA, v.iter().flatten().copied());
        }
        AttrValues::I64(v) => {
            bits(out, PRESENT, v.iter().map(Option::is_some));
            buf.clear();
            let mut count = 0;
            for &x in v.iter().flatten() {
                varint(buf, zigzag64(x));
                count += 1;
            }
            stream(out, DATA, VARINT, count, None, buf);
        }
        AttrValues::F64(v) => {
            bits(out, PRESENT, v.iter().map(Option::is_some));
            buf.clear();
            let mut count = 0;
            for x in v.iter().flatten() {
                buf.extend_from_slice(&x.to_le_bytes());
                count += 1;
            }
            stream(out, DATA, RAW, count, None, buf);
        }
        AttrValues::Str(v) => strings(v, out, buf),
    }
}

fn strings(values: &[Option<String>], out: &mut Vec<u8>, buf: &mut Vec<u8>) {
    let mut index: HashMap<&str, u32> = HashMap::new();
    let mut entries: Vec<&str> = Vec::new();
    let mut codes = Vec::new();
    for s in values.iter().flatten() {
        let code = *index.entry(s).or_insert_with(|| {
            entries.push(s);
            entries.len() as u32 - 1
        });
        codes.push(code);
    }

    varint(out, 4);
    bits(out, PRESENT, values.iter().map(Option::is_some));
    let lengths: Vec<u32> = entries.iter().map(|s| s.len() as u32).collect();
    int_stream(out, buf, DICT_LENGTHS, &lengths, false);
    int_stream(out, buf, STRING_CODES, &codes, false);
    buf.clear();
    for s in &entries {
        buf.extend_from_slice(s.as_bytes());
    }
    stream(out, DICT_DATA, RAW, buf.len(), None, buf);
}

// Run-length streams hold the run lengths first, then the values; the header counts both halves.
fn int_stream(out: &mut Vec<u8>, buf: &mut Vec<u8>, kind: u8, values: &[u32], rle: bool) {
    buf.clear();
    if !rle {
        for &v in values {
            varint(buf, u64::from(v));
        }
        stream(out, kind, VARINT, values.len(), None, buf);
        return;
    }
    let runs = || values.chunk_by(|a, b| a == b);
    for run in runs() {
        varint(buf, run.len() as u64);
    }
    for run in runs() {
        varint(buf, u64::from(run[0]));
    }
    let run_count = runs().count();
    stream(
        out,
        kind,
        RLE_VARINT,
        2 * run_count,
        Some((run_count, values.len())),
        buf,
    );
}

fn bits(out: &mut Vec<u8>, kind: u8, bits: impl Iterator<Item = bool>) {
    let mut packed: Vec<u8> = Vec::new();
    let mut count = 0;
    for bit in bits {
        if count % 8 == 0 {
            packed.push(0);
        }
        *packed.last_mut().expect("pushed above") |= u8::from(bit) << (count % 8);
        count += 1;
    }
    let mut rle = Vec::new();
    byte_rle(&packed, &mut rle);
    stream(out, kind, BYTE_RLE, count, None, &rle);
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

fn string(out: &mut Vec<u8>, s: &str) {
    varint(out, s.len() as u64);
    out.extend_from_slice(s.as_bytes());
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
