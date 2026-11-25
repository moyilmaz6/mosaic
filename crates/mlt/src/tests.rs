use std::cell::RefCell;
use std::collections::BTreeSet;
use std::ops::Range;

use kiln_core::GridXY;

use crate::{AttrView, EncodeScratch, Geometry, LayerView, Lines, OutType, Polygons, encode_layer};

// A decoder written from the MLT v1 spec, not from the encoder: stream metadata is read by its bit
// fields, so a wrong code or count shows up as a decode failure or a different value.
#[derive(Debug, PartialEq)]
struct Layer {
    name: String,
    extent: u32,
    ids: Option<Vec<u64>>,
    geometry: Vec<Shape>,
    props: Vec<(String, u8, Vec<Option<Value>>)>,
}

#[derive(Debug, PartialEq)]
enum Shape {
    Point(GridXY),
    Lines(Vec<Vec<GridXY>>),
    Polygons(Vec<Vec<Vec<GridXY>>>),
}

#[derive(Debug, PartialEq)]
enum Value {
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
}

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn byte(&mut self) -> u8 {
        self.at += 1;
        self.b[self.at - 1]
    }

    fn take(&mut self, n: usize) -> &'a [u8] {
        self.at += n;
        &self.b[self.at - n..self.at]
    }

    fn varint(&mut self) -> u64 {
        let (mut v, mut shift) = (0u64, 0);
        loop {
            let b = self.byte();
            v |= u64::from(b & 0x7f) << shift;
            if b & 0x80 == 0 {
                return v;
            }
            shift += 7;
        }
    }

    fn string(&mut self) -> String {
        let n = self.varint() as usize;
        String::from_utf8(self.take(n).to_vec()).expect("utf-8")
    }

    fn done(&self) -> bool {
        self.at == self.b.len()
    }
}

struct Stream {
    kind: u8,
    values: Vec<u64>,
    bytes: Vec<u8>,
}

const PHYSICAL_NONE: u8 = 0;
const PHYSICAL_FASTPFOR: u8 = 1;
const PHYSICAL_VARINT: u8 = 2;
const LOGICAL_NONE: u8 = 0;
const LOGICAL_COMPONENTWISE_DELTA: u8 = 2;
const LOGICAL_RLE: u8 = 3;

thread_local! {
    static SEEN: RefCell<BTreeSet<String>> = RefCell::default();
}

fn seen(what: String) {
    SEEN.with_borrow_mut(|s| s.insert(what));
}

fn stream(r: &mut Reader<'_>, booleans: bool) -> Stream {
    let kind = r.byte();
    let encoding = r.byte();
    seen(format!("encoding {encoding:#04x}"));
    let (logical, logical2, physical) = (encoding >> 5, encoding >> 2 & 7, encoding & 3);
    assert_eq!(logical2, LOGICAL_NONE);
    let n = r.varint() as usize;
    let len = r.varint() as usize;
    let rle =
        (logical == LOGICAL_RLE && physical != PHYSICAL_NONE).then(|| (r.varint(), r.varint()));
    let mut p = Reader {
        b: r.take(len),
        at: 0,
    };
    let mut s = Stream {
        kind,
        values: Vec::new(),
        bytes: Vec::new(),
    };
    match (logical, physical) {
        (LOGICAL_RLE, PHYSICAL_NONE) => {
            assert!(booleans);
            while !p.done() {
                let h = p.byte();
                if h < 128 {
                    let v = p.byte();
                    s.bytes.extend(std::iter::repeat_n(v, usize::from(h) + 3));
                } else {
                    s.bytes.extend_from_slice(p.take(256 - usize::from(h)));
                }
            }
            s.values = (0..n)
                .map(|i| u64::from(s.bytes[i / 8] >> (i % 8) & 1))
                .collect();
        }
        (LOGICAL_NONE, PHYSICAL_NONE) => s.bytes = p.take(len).to_vec(),
        (_, PHYSICAL_VARINT | PHYSICAL_FASTPFOR) => {
            let raw: Vec<u64> = if physical == PHYSICAL_VARINT {
                (0..n).map(|_| p.varint()).collect()
            } else {
                fast_pfor(p.take(len), n)
            };
            s.values = match logical {
                LOGICAL_NONE => raw,
                LOGICAL_RLE => {
                    let (runs, expanded) = rle.expect("rle header");
                    assert_eq!(n as u64, 2 * runs);
                    let (lengths, values) = raw.split_at(runs as usize);
                    let values: Vec<u64> = lengths
                        .iter()
                        .zip(values)
                        .flat_map(|(&l, &v)| std::iter::repeat_n(v, l as usize))
                        .collect();
                    assert_eq!(values.len() as u64, expanded);
                    values
                }
                LOGICAL_COMPONENTWISE_DELTA => {
                    assert_eq!(n % 2, 0);
                    let (mut x, mut y) = (0i64, 0i64);
                    raw.as_chunks::<2>()
                        .0
                        .iter()
                        .flat_map(|&[dx, dy]| {
                            x += unzigzag(dx);
                            y += unzigzag(dy);
                            [x as u64, y as u64]
                        })
                        .collect()
                }
                other => panic!("unexpected logical encoding {other}"),
            };
        }
        other => panic!("unexpected encoding {other:?}"),
    }
    assert!(p.done(), "stream {kind:#x} has trailing bytes");
    s
}

// FastPFOR<256> + VariableByte as big-endian words: `aligned`, then pages of at most 65,536 values, then the tail.
fn fast_pfor(payload: &[u8], n: usize) -> Vec<u64> {
    let (words, rest) = payload.as_chunks::<4>();
    assert!(rest.is_empty(), "FastPFOR payload is whole words");
    let words: Vec<u32> = words.iter().map(|&w| u32::from_be_bytes(w)).collect();
    let aligned = words[0] as usize;
    assert!(aligned.is_multiple_of(256) && aligned <= n);
    let mut out: Vec<u64> = Vec::with_capacity(n);
    let mut at = 1;
    while out.len() < aligned {
        if !out.is_empty() {
            seen("pfor page 2".to_owned());
        }
        let blocks = (aligned - out.len()).min(65_536) / 256;
        let meta = at + words[at] as usize;
        let mut packed = at + 1;
        let byte_size = words[meta] as usize;
        let container: Vec<u8> = words[meta + 1..meta + 1 + byte_size.div_ceil(4)]
            .iter()
            .flat_map(|w| w.to_le_bytes())
            .collect();
        at = meta + 1 + byte_size.div_ceil(4);
        let bitmap = words[at];
        at += 1;
        assert_eq!(bitmap & 1, 0, "width 1 exceptions are stored nowhere");
        let mut exceptions: Vec<std::vec::IntoIter<u64>> = vec![Vec::new().into_iter(); 33];
        for (w, e) in exceptions.iter_mut().enumerate().skip(2) {
            if bitmap >> (w - 1) & 1 == 1 {
                let size = words[at] as usize;
                let len = (size * w).div_ceil(32);
                *e = unpack(&words[at + 1..at + 1 + len], w, size).into_iter();
                at += 1 + len;
            }
        }
        let mut c = 0;
        for _ in 0..blocks {
            let (b, count) = (usize::from(container[c]), container[c + 1]);
            c += 2;
            let base = out.len();
            out.extend(unpack(&words[packed..packed + 8 * b], b, 256));
            packed += 8 * b;
            if b == 32 {
                seen("pfor b 32".to_owned());
            }
            if count > 0 {
                let width = usize::from(container[c]) - b;
                c += 1;
                seen(format!("pfor exception width {width}"));
                for &k in &container[c..c + usize::from(count)] {
                    let high = if width == 1 {
                        1
                    } else {
                        exceptions[width].next().expect("exception")
                    };
                    out[base + usize::from(k)] |= high << b;
                }
                c += usize::from(count);
            }
        }
        assert_eq!(packed, meta, "packed blocks end at the page's metadata");
        assert_eq!(c, byte_size, "byte container fully read");
        assert!(container[c..].iter().all(|&b| b == 0));
        assert!(exceptions.iter_mut().all(|e| e.next().is_none()));
    }
    let tail: Vec<u8> = words[at..].iter().flat_map(|w| w.to_le_bytes()).collect();
    let mut i = 0;
    while out.len() < n {
        seen("pfor variable byte tail".to_owned());
        let (mut v, mut shift) = (0u64, 0);
        loop {
            let byte = tail[i];
            i += 1;
            v |= u64::from(byte & 0x7f) << shift;
            if byte & 0x80 != 0 {
                break;
            }
            shift += 7;
        }
        out.push(v);
    }
    assert!(tail.len() - i < 4 && tail[i..].iter().all(|&b| b == 0));
    out
}

fn unpack(words: &[u32], b: usize, n: usize) -> Vec<u64> {
    assert_eq!(words.len(), (n * b).div_ceil(32));
    if b == 0 {
        return vec![0; n];
    }
    let mask = (1u64 << b) - 1;
    (0..n)
        .map(|j| {
            let (w, off) = (j * b / 32, j * b % 32);
            let lo = u64::from(words[w]);
            let hi = words.get(w + 1).map_or(0, |&h| u64::from(h));
            (lo | hi << 32) >> off & mask
        })
        .collect()
}

fn unzigzag(v: u64) -> i64 {
    (v >> 1) as i64 ^ -((v & 1) as i64)
}

const POINT: u64 = 0;
const LINE_STRING: u64 = 1;
const POLYGON: u64 = 2;
const MULTI_LINE_STRING: u64 = 4;
const MULTI_POLYGON: u64 = 5;

fn decode_all(mut tile: &[u8]) -> Vec<Layer> {
    let mut layers = Vec::new();
    while !tile.is_empty() {
        let mut r = Reader { b: tile, at: 0 };
        let len = r.varint() as usize;
        layers.push(decode_layer(&tile[r.at..r.at + len]));
        tile = &tile[r.at + len..];
    }
    layers
}

fn decode_layer(body: &[u8]) -> Layer {
    let mut r = Reader { b: body, at: 0 };
    assert_eq!(r.byte(), 1, "layer tag");
    let name = r.string();
    assert!(!name.is_empty());
    let extent = r.varint() as u32;
    let columns: Vec<(u8, Option<String>)> = (0..r.varint())
        .map(|_| {
            let ty = r.byte();
            (ty, (ty >= 0x0A).then(|| r.string()))
        })
        .collect();
    let mut layer = Layer {
        name,
        extent,
        ids: None,
        geometry: Vec::new(),
        props: Vec::new(),
    };
    for (ty, name) in columns {
        match ty {
            0x02 => layer.ids = Some(stream(&mut r, false).values),
            0x04 => layer.geometry = geometry(&mut r),
            _ => {
                let n = layer.geometry.len();
                let values = property(&mut r, ty, n);
                layer.props.push((name.expect("named"), ty, values));
            }
        }
    }
    assert!(r.done(), "layer has trailing bytes");
    layer
}

fn geometry(r: &mut Reader<'_>) -> Vec<Shape> {
    let count = r.varint();
    let types = stream(r, false).values;
    let (mut geometries, mut parts, mut rings, mut xy) = (None, None, None, None);
    for _ in 1..count {
        let s = stream(r, false);
        let slot = match s.kind {
            0x31 => &mut geometries,
            0x32 => &mut parts,
            0x33 => &mut rings,
            0x13 => &mut xy,
            k => panic!("unexpected geometry stream {k:#x}"),
        };
        *slot = Some(s.values);
    }
    let it = |v: &Option<Vec<u64>>, i: &mut usize| {
        *i += 1;
        v.as_ref().expect("stream")[*i - 1] as usize
    };
    let xy = xy.expect("vertices");
    let (mut gi, mut pi, mut ri, mut vi) = (0, 0, 0, 0);
    let vertices = |n: usize, vi: &mut usize| -> Vec<GridXY> {
        let v = (*vi..*vi + n)
            .map(|i| GridXY {
                x: xy[2 * i] as i32,
                y: xy[2 * i + 1] as i32,
            })
            .collect();
        *vi += n;
        v
    };
    let shapes: Vec<Shape> = types
        .iter()
        .map(|&t| match t {
            POINT => Shape::Point(vertices(1, &mut vi)[0]),
            LINE_STRING | MULTI_LINE_STRING => {
                let n = if t == LINE_STRING {
                    1
                } else {
                    it(&geometries, &mut gi)
                };
                Shape::Lines(
                    (0..n)
                        .map(|_| vertices(it(&parts, &mut pi), &mut vi))
                        .collect(),
                )
            }
            POLYGON | MULTI_POLYGON => {
                let n = if t == POLYGON {
                    1
                } else {
                    it(&geometries, &mut gi)
                };
                Shape::Polygons(
                    (0..n)
                        .map(|_| {
                            (0..it(&parts, &mut pi))
                                .map(|_| vertices(it(&rings, &mut ri), &mut vi))
                                .collect()
                        })
                        .collect(),
                )
            }
            t => panic!("unexpected geometry type {t}"),
        })
        .collect();
    assert_eq!(2 * vi, xy.len());
    shapes
}

fn property(r: &mut Reader<'_>, ty: u8, n: usize) -> Vec<Option<Value>> {
    let streams = (ty & !1 == 0x1C).then(|| r.varint());
    let present: Vec<bool> = if ty & 1 == 1 {
        stream(r, true).values.iter().map(|&b| b == 1).collect()
    } else {
        vec![true; n]
    };
    assert_eq!(present.len(), n);
    let shown = present.iter().filter(|&&p| p).count();
    let values: Vec<Value> = match ty & !1 {
        0x0A => stream(r, true)
            .values
            .iter()
            .map(|&b| Value::Bool(b == 1))
            .collect(),
        0x10 | 0x14 => stream(r, false)
            .values
            .iter()
            .map(|&v| Value::Int(unzigzag(v)))
            .collect(),
        0x1A => stream(r, false)
            .bytes
            .as_chunks::<8>()
            .0
            .iter()
            .map(|&c| Value::Float(f64::from_le_bytes(c)))
            .collect(),
        0x1C => {
            let mut lengths = None;
            let mut codes = None;
            let mut data = None;
            let mut plain = false;
            let (mut symbol_lens, mut table) = (None, None);
            let mut kinds = Vec::new();
            for _ in 0..streams.expect("stream count") - u64::from(ty & 1) {
                let s = stream(r, false);
                kinds.push(s.kind);
                match s.kind {
                    0x36 => lengths = Some(s.values),
                    0x30 => {
                        plain = true;
                        lengths = Some(s.values);
                    }
                    0x22 => codes = Some(s.values),
                    0x10 | 0x11 => data = Some(s.bytes),
                    0x35 => symbol_lens = Some(s.values),
                    0x15 => table = Some(s.bytes),
                    k => panic!("unexpected string stream {k:#x}"),
                }
            }
            let mut data = data.expect("string data");
            if let Some(symbol_lens) = symbol_lens {
                assert_eq!(
                    kinds,
                    [0x35, 0x15, 0x36, 0x11, 0x22],
                    "FSST streams are positional"
                );
                data = fsst_decode(&symbol_lens, &table.expect("symbol table"), &data);
            }
            let mut at = 0;
            let strings: Vec<String> = lengths
                .expect("lengths")
                .iter()
                .map(|&l| {
                    at += l as usize;
                    String::from_utf8(data[at - l as usize..at].to_vec()).expect("utf-8")
                })
                .collect();
            assert_eq!(at, data.len());
            if plain {
                assert!(codes.is_none());
                strings.into_iter().map(Value::Str).collect()
            } else {
                codes
                    .expect("codes")
                    .iter()
                    .map(|&c| Value::Str(strings[c as usize].clone()))
                    .collect()
            }
        }
        t => panic!("unexpected column type {t:#x}"),
    };
    assert_eq!(values.len(), shown);
    let mut values = values.into_iter();
    present
        .into_iter()
        .map(|p| if p { values.next() } else { None })
        .collect()
}

fn fsst_decode(lens: &[u64], table: &[u8], corpus: &[u8]) -> Vec<u8> {
    assert!(lens.len() <= 255);
    let mut at = 0;
    let symbols: Vec<&[u8]> = lens
        .iter()
        .map(|&l| {
            assert!((1..=8).contains(&l));
            at += l as usize;
            &table[at - l as usize..at]
        })
        .collect();
    assert_eq!(at, table.len());
    let (mut out, mut i) = (Vec::new(), 0);
    while i < corpus.len() {
        if corpus[i] == 255 {
            seen("fsst escape".to_owned());
            out.push(corpus[i + 1]);
            i += 2;
        } else {
            out.extend_from_slice(symbols[usize::from(corpus[i])]);
            i += 1;
        }
    }
    out
}

fn xy(v: &[(i32, i32)]) -> Vec<GridXY> {
    v.iter().map(|&(x, y)| GridXY { x, y }).collect()
}

fn ranges(lens: &[u32]) -> Vec<Range<u32>> {
    let mut at = 0;
    lens.iter()
        .map(|&n| {
            at += n;
            at - n..at
        })
        .collect()
}

fn encode(v: &LayerView<'_>) -> Vec<u8> {
    let mut out = Vec::new();
    encode_layer(v, &mut EncodeScratch::default(), &mut out);
    out
}

fn attr<'a>(name: &'a str, ty: OutType, present: &'a [u64], values: &'a [u64]) -> AttrView<'a> {
    AttrView {
        name,
        ty,
        present,
        values,
        dict: &[],
        bytes: &[],
    }
}

#[test]
fn points_and_every_property_type_round_trip() {
    let points = xy(&[(10, 20), (-5, 4095), (4096, -64)]);
    let (all, some) = ([0b111], [0b101]);
    let dict = ranges(&[4, 4]);
    let area = [1.5f64.to_bits(), 0, (-0.25f64).to_bits()];
    let attrs = [
        attr("open", OutType::Bool, &all, &[1, 0, 1]),
        attr("rank", OutType::I64, &some, &[-3i64 as u64, 0, 7]),
        attr(
            "pop",
            OutType::I64,
            &all,
            &[1 << 40, 2, -(1i64 << 35) as u64],
        ),
        attr("area", OutType::F64, &some, &area),
        AttrView {
            dict: &dict,
            bytes: b"parkcafe",
            ..attr("name", OutType::Str, &some, &[1, 0, 1])
        },
        attr("unused", OutType::I64, &[0], &[0, 0, 0]),
    ];
    let order = [2, 0, 1];
    let view = LayerView {
        name: "poi",
        extent: 4096,
        order: &order,
        ids: Some(&[11, 1 << 52, 13]),
        geometry: Geometry::Points(&points),
        attrs: &attrs,
    };
    let s = |v: &str| Some(Value::Str(v.to_owned()));
    let expected = Layer {
        name: "poi".to_owned(),
        extent: 4096,
        ids: Some(vec![13, 11, 1 << 52]),
        geometry: order
            .iter()
            .map(|&f| Shape::Point(points[f as usize]))
            .collect(),
        props: vec![
            (
                "open".to_owned(),
                0x0A,
                vec![
                    Some(Value::Bool(true)),
                    Some(Value::Bool(true)),
                    Some(Value::Bool(false)),
                ],
            ),
            (
                "rank".to_owned(),
                0x11,
                vec![Some(Value::Int(7)), Some(Value::Int(-3)), None],
            ),
            (
                "pop".to_owned(),
                0x14,
                vec![
                    Some(Value::Int(-(1 << 35))),
                    Some(Value::Int(1 << 40)),
                    Some(Value::Int(2)),
                ],
            ),
            (
                "area".to_owned(),
                0x1B,
                vec![Some(Value::Float(-0.25)), Some(Value::Float(1.5)), None],
            ),
            ("name".to_owned(), 0x1D, vec![s("cafe"), s("cafe"), None]),
        ],
    };
    assert_eq!(decode_all(&encode(&view)), vec![expected]);
}

#[test]
fn lines_and_polygons_round_trip_in_one_tile() {
    let line_xy = xy(&[
        (0, 0),
        (10, 0),
        (10, 10),
        (5, 5),
        (6, 6),
        (100, 100),
        (101, 99),
    ]);
    let line_runs = ranges(&[3, 2, 2]);
    let line_features = [0..1, 1..3];
    let lines = LayerView {
        name: "roads",
        extent: 4096,
        order: &[1, 0],
        ids: None,
        geometry: Geometry::Lines(Lines {
            features: &line_features,
            lines: &line_runs,
            xy: &line_xy,
        }),
        attrs: &[],
    };
    let poly_xy = xy(&[
        (0, 0),
        (8, 0),
        (8, 8),
        (0, 8),
        (2, 2),
        (2, 4),
        (4, 4),
        (20, 20),
        (24, 20),
        (24, 24),
        (30, 30),
        (34, 30),
        (34, 34),
    ]);
    let rings = ranges(&[4, 3, 3, 3]);
    let polygons = [0..2, 2..3, 3..4];
    let poly_features = [0..1, 1..3];
    let water = LayerView {
        name: "water",
        extent: 512,
        order: &[0, 1],
        ids: Some(&[5, 6]),
        geometry: Geometry::Polygons(Polygons {
            features: &poly_features,
            polygons: &polygons,
            rings: &rings,
            xy: &poly_xy,
        }),
        attrs: &[],
    };
    let mut tile = encode(&lines);
    tile.extend(encode(&water));
    let ring = |r: Range<u32>| poly_xy[r.start as usize..r.end as usize].to_vec();
    let expected = vec![
        Layer {
            name: "roads".to_owned(),
            extent: 4096,
            ids: None,
            geometry: vec![
                Shape::Lines(vec![line_xy[3..5].to_vec(), line_xy[5..7].to_vec()]),
                Shape::Lines(vec![line_xy[0..3].to_vec()]),
            ],
            props: Vec::new(),
        },
        Layer {
            name: "water".to_owned(),
            extent: 512,
            ids: Some(vec![5, 6]),
            geometry: vec![
                Shape::Polygons(vec![vec![ring(0..4), ring(4..7)]]),
                Shape::Polygons(vec![vec![ring(7..10)], vec![ring(10..13)]]),
            ],
            props: Vec::new(),
        },
    ];
    assert_eq!(decode_all(&tile), expected);
}

// FastPFOR and FSST are our own encoders of a wire format MapLibre must read: pages, exceptions, tail and escapes.
#[test]
fn fastpfor_and_fsst_streams_round_trip() {
    const N: usize = 70_000;
    const ENTRIES: usize = 3_000;
    let mut seed = 1u64;
    let mut next = || {
        seed = seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (seed >> 33) as i32 & 4095
    };
    let points: Vec<GridXY> = (0..N)
        .map(|_| GridXY {
            x: next(),
            y: next(),
        })
        .collect();
    let n: Vec<i64> = (0..N)
        .map(|i| match i {
            768..1024 => i64::from(if i == 800 { i32::MIN } else { 0 }),
            1300 => 8,
            1792..2048 => i64::from(i32::MIN),
            _ if i == N - 1 => i64::from(i32::MIN),
            _ => (i * 7 % 8) as i64,
        })
        .collect();
    let words = [
        "via", "piazza", "della", "santa", "maria", "corso", "vittorio", "emanuele",
    ];
    let names: Vec<String> = (0..ENTRIES)
        .map(|e| match e {
            0 => String::new(),
            1 => "~".to_owned(),
            _ => format!("{} {} {e}", words[e % 8], words[e / 8 % 8]),
        })
        .collect();
    let dict = ranges(&names.iter().map(|s| s.len() as u32).collect::<Vec<_>>());
    let bytes = names.concat().into_bytes();
    let codes: Vec<u64> = (0..N).map(|i| (i % ENTRIES) as u64).collect();
    let all = vec![u64::MAX; N.div_ceil(64)];
    let values: Vec<u64> = n.iter().map(|&v| v as u64).collect();
    let attrs = [
        attr("n", OutType::I64, &all, &values),
        AttrView {
            dict: &dict,
            bytes: &bytes,
            ..attr("name", OutType::Str, &all, &codes)
        },
    ];
    let order: Vec<u32> = (0..N as u32).collect();
    let view = LayerView {
        name: "dense",
        extent: 4096,
        order: &order,
        ids: None,
        geometry: Geometry::Points(&points),
        attrs: &attrs,
    };
    let expected = Layer {
        name: "dense".to_owned(),
        extent: 4096,
        ids: None,
        geometry: points.iter().map(|&p| Shape::Point(p)).collect(),
        props: vec![
            (
                "n".to_owned(),
                0x10,
                n.iter().map(|&v| Some(Value::Int(v))).collect(),
            ),
            (
                "name".to_owned(),
                0x1C,
                (0..N)
                    .map(|i| Some(Value::Str(names[i % ENTRIES].clone())))
                    .collect(),
            ),
        ],
    };
    assert_eq!(decode_all(&encode(&view)), vec![expected]);
    let seen = SEEN.take();
    for path in [
        "encoding 0x01",
        "encoding 0x41",
        "pfor page 2",
        "pfor b 32",
        "pfor exception width 1",
        "pfor exception width 32",
        "pfor variable byte tail",
        "fsst escape",
    ] {
        assert!(
            seen.contains(path),
            "the fixture never reached {path}: {seen:?}"
        );
    }
}
