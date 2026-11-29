use std::collections::HashMap;
use std::mem::size_of_val;

use bytemuck::{Pod, Zeroable};
use kiln_core::{Counts, KeepZoom, Pos};
use kiln_settings::AttrKind;
use kiln_store::RangeRow;

use crate::attrs::AttrPath;
use crate::map::Raw;
use crate::spill::{get_xy, put_xy};

// One row group's output for one dataset in flat arrays; `local` is a feature's row in the row group.
#[derive(Debug)]
pub(crate) struct Chunk {
    pub features: Vec<FeatDesc>,
    pub parts: Vec<PartDesc>,
    pub pieces: Vec<PieceDesc>,
    pub interiors: Vec<InteriorDesc>,
    pub wide: Vec<WideDesc>,
    pub xy: Vec<Pos>,
    pub keep: Vec<KeepZoom>,
    // Strokes: parallel to `xy`; empty otherwise.
    pub along: Vec<u32>,
    // One per listed attribute, in settings order; values of the features in order.
    pub attrs: Vec<AttrColumn>,
    // Strokes: each feature's ranges from `FeatDesc::range`, tuple ids local to the tuple table in force.
    pub ranges: Vec<RangeRow>,
    // A new tuple table, in force for this chunk and the chunks after it up to the next one.
    pub tuples: Option<Tuples>,
    pub classes: ClassDict,
    pub counts: Counts,
}

// One column per tuple field over `len` tuple rows.
#[derive(Debug)]
pub(crate) struct Tuples {
    pub columns: Vec<AttrColumn>,
    pub len: u32,
}

// id: low word first. fact: area_m2 (polygon), length_m (line), 0 (point). class: chunk-local code.
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
#[repr(C)]
pub(crate) struct FeatDesc {
    pub id: [u64; 2],
    pub tiebreak: u64,
    pub fact: f64,
    pub local: u32,
    pub part: u32,
    pub parts: u32,
    pub range: u32,
    pub ranges: u32,
    pub source_part: u32,
    pub class: u16,
    pub _0: u16,
    pub piece: u32,
}

// polygon: part index of this part's outer ring; role: `PartRole` code.
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
#[repr(C)]
pub(crate) struct PartDesc {
    pub size: f64,
    pub polygon: u32,
    pub keep: KeepZoom,
    pub role: u8,
    pub _0: u8,
}

// cell: z13 Hilbert index; vertex, count: a range of xy and keep; bbox: vertex extent in cell size / 16384 from the cell centre, rounded outward, saturated.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
#[repr(C)]
pub(crate) struct PieceDesc {
    pub cell: u32,
    pub local: u32,
    pub part: u32,
    pub offset: u32,
    pub vertex: u32,
    pub count: u32,
    pub left: u16,
    pub right: u16,
    pub class: u16,
    pub flags: u8,
    pub corner: i8,
    pub bbox: [i16; 4],
}

impl PieceDesc {
    // The piece is its whole part: no staircase.
    pub const WHOLE: u8 = 1;
    // Every piece of the feature is in this cell.
    pub const LOCAL: u8 = 2;
}

// key: the node's first z13 Hilbert index << 8 | its level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
#[repr(C)]
pub(crate) struct InteriorDesc {
    pub key: u64,
    pub local: u32,
    pub part: u32,
    pub winding: i8,
    pub _0: [u8; 7],
}

// A polygon feature with a piece outside LOCAL: its index in `Chunk::features` and the box of its pieces' vertices, inclusive.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
#[repr(C)]
pub(crate) struct WideDesc {
    pub feature: u32,
    pub lo: Pos,
    pub hi: Pos,
}

// Valid bits, one per feature, beside the packed values of the valid ones.
#[derive(Clone, Debug)]
pub(crate) struct AttrColumn {
    pub valid: Vec<u64>,
    pub len: u32,
    pub values: AttrValues,
}

// Lists hold item counts; a map is a list of key, value pairs (its count is the pair count).
#[derive(Clone, Debug)]
pub(crate) enum AttrValues {
    Bool(Vec<u64>),
    Int(Vec<i64>),
    Float(Vec<f64>),
    Str {
        lens: Vec<u32>,
        bytes: Vec<u8>,
    },
    List {
        counts: Vec<u32>,
        lens: Vec<u32>,
        bytes: Vec<u8>,
    },
}

// Chunk-local class keys (subtype, class); a length of `ClassDict::NONE` is an absent value.
#[derive(Debug, Default)]
pub(crate) struct ClassDict {
    pub lens: Vec<[u32; 2]>,
    pub bytes: Vec<u8>,
    index: HashMap<Vec<u8>, u16>,
    probe: Vec<u8>,
}

impl Clone for ClassDict {
    fn clone(&self) -> ClassDict {
        ClassDict {
            lens: self.lens.clone(),
            bytes: self.bytes.clone(),
            index: self.index.clone(),
            probe: Vec::new(),
        }
    }
}

impl ClassDict {
    pub const NONE: u32 = u32::MAX;

    // The code of a key, added when new; None past u16 codes.
    pub fn code(&mut self, key: [Option<&[u8]>; 2]) -> Option<u16> {
        let lens = key.map(|k| k.map_or(Self::NONE, |b| b.len() as u32));
        self.probe.clear();
        lens.iter()
            .for_each(|l| self.probe.extend_from_slice(&l.to_le_bytes()));
        key.iter()
            .flatten()
            .for_each(|b| self.probe.extend_from_slice(b));
        if let Some(&code) = self.index.get(&self.probe[..]) {
            return Some(code);
        }
        let code = u16::try_from(self.lens.len())
            .ok()
            .filter(|&c| c < u16::MAX)?;
        self.index.insert(self.probe.clone(), code);
        self.lens.push(lens);
        self.bytes.extend_from_slice(&self.probe[8..]);
        Some(code)
    }
}

impl AttrColumn {
    // An empty column of the stored form of `kind`.
    pub fn new(kind: AttrKind, rows: usize) -> AttrColumn {
        let words = rows.div_ceil(64);
        AttrColumn {
            valid: Vec::with_capacity(words),
            len: 0,
            values: match kind.stored() {
                AttrKind::Bool => AttrValues::Bool(Vec::with_capacity(words)),
                AttrKind::Int => AttrValues::Int(Vec::new()),
                AttrKind::Float => AttrValues::Float(Vec::new()),
                AttrKind::String => AttrValues::Str {
                    lens: Vec::new(),
                    bytes: Vec::new(),
                },
                _ => AttrValues::List {
                    counts: Vec::new(),
                    lens: Vec::new(),
                    bytes: Vec::new(),
                },
            },
        }
    }

    // Row `i`'s value, rows set in ascending order; a value of another kind is not set.
    pub fn put_str(&mut self, i: usize, value: &[u8]) {
        if let AttrValues::Str { lens, bytes } = &mut self.values {
            lens.push(value.len() as u32);
            bytes.extend_from_slice(value);
            self.set(i);
        }
    }

    pub fn put_int(&mut self, i: usize, value: i64) {
        if let AttrValues::Int(values) = &mut self.values {
            values.push(value);
            self.set(i);
        }
    }

    pub fn put_float(&mut self, i: usize, value: f64) {
        if let AttrValues::Float(values) = &mut self.values {
            values.push(value);
            self.set(i);
        }
    }

    pub fn put_map<'v>(&mut self, i: usize, pairs: impl IntoIterator<Item = (&'v [u8], &'v [u8])>) {
        if let AttrValues::List {
            counts,
            lens,
            bytes,
        } = &mut self.values
        {
            let mut n = 0;
            for (key, value) in pairs {
                for s in [key, value] {
                    lens.push(s.len() as u32);
                    bytes.extend_from_slice(s);
                }
                n += 1;
            }
            counts.push(n);
            self.set(i);
        }
    }

    fn set(&mut self, i: usize) {
        if self.valid.len() <= i >> 6 {
            self.valid.resize((i >> 6) + 1, 0);
        }
        self.valid[i >> 6] |= 1 << (i & 63);
        self.len += 1;
    }

    fn bytes(&self) -> usize {
        size_of_val(self.valid.as_slice())
            + match &self.values {
                AttrValues::Bool(v) => size_of_val(v.as_slice()),
                AttrValues::Int(v) => size_of_val(v.as_slice()),
                AttrValues::Float(v) => size_of_val(v.as_slice()),
                AttrValues::Str { lens, bytes } => size_of_val(lens.as_slice()) + bytes.len(),
                AttrValues::List {
                    counts,
                    lens,
                    bytes,
                } => size_of_val(counts.as_slice()) + size_of_val(lens.as_slice()) + bytes.len(),
            }
    }
}

impl Chunk {
    pub fn new(attrs: &[AttrPath], rows: usize, vertices: usize) -> Chunk {
        Chunk {
            features: Vec::with_capacity(rows),
            parts: Vec::with_capacity(rows),
            pieces: Vec::with_capacity(rows),
            interiors: Vec::new(),
            wide: Vec::new(),
            xy: Vec::with_capacity(vertices),
            keep: Vec::with_capacity(vertices),
            along: Vec::new(),
            attrs: attrs
                .iter()
                .map(|a| AttrColumn::new(a.kind, rows))
                .collect(),
            ranges: Vec::new(),
            tuples: None,
            classes: ClassDict::default(),
            counts: Counts::default(),
        }
    }

    pub fn bytes(&self) -> u64 {
        let attrs: usize = self
            .attrs
            .iter()
            .chain(self.tuples.iter().flat_map(|t| &t.columns))
            .map(AttrColumn::bytes)
            .sum();
        (size_of_val(self.features.as_slice())
            + size_of_val(self.ranges.as_slice())
            + size_of_val(self.parts.as_slice())
            + size_of_val(self.pieces.as_slice())
            + size_of_val(self.interiors.as_slice())
            + size_of_val(self.wide.as_slice())
            + size_of_val(self.xy.as_slice())
            + size_of_val(self.keep.as_slice())
            + size_of_val(self.along.as_slice())
            + size_of_val(self.classes.lens.as_slice())
            + self.classes.bytes.len()
            + attrs) as u64
    }
}

// join: z8 Hilbert index of the owning cell; cut: `LineChunk::cuts` entry, NO_CUT for a whole part.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
#[repr(C)]
pub(crate) struct LineRec {
    pub id: [u64; 2],
    pub start: u32,
    pub source_part: u32,
    pub row: u32,
    pub join: u32,
    pub class: u16,
    pub _0: u16,
    pub cut: u32,
}

pub(crate) const NO_CUT: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
#[repr(C)]
pub(crate) struct LineCut {
    pub window: [f64; 2],
    pub piece: u32,
    pub _0: u32,
}

// A range attribute value of a row: `attr` indexes `range_attributes`; its value bytes are values[value..value + len].
// between: the fractions as read, when `whole` is 0.
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
#[repr(C)]
pub(crate) struct RangedRec {
    pub between: [f64; 2],
    pub value: u32,
    pub len: u32,
    pub row: u32,
    pub attr: u16,
    pub whole: u16,
}

// What centre matching reads of a line row: its name's hash (0 when it has none), its route refs'
// hashes as `LineChunk::refs[refs..refs + n_refs]`, sorted, its travel direction (1 along its
// vertices, -1 against, 0 either or none), and whether it is a ramp (1), which never pairs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
#[repr(C)]
pub(crate) struct Way {
    pub name: u64,
    pub refs: u32,
    pub n_refs: u16,
    pub oneway: i8,
    pub link: u8,
}

// One row group's lines for one line dataset, flat; per source row the tuple head (its `attributes` field bytes) and its ranged values,
// and with centre lines its way.
#[derive(Clone, Debug, Default)]
pub(crate) struct LineChunk {
    pub lines: Vec<LineRec>,
    pub cuts: Vec<LineCut>,
    pub xy: Vec<Pos>,
    pub head: Vec<u8>,
    pub head_ends: Vec<u32>,
    pub ranged: Vec<RangedRec>,
    pub ranged_ends: Vec<u32>,
    pub values: Vec<u8>,
    pub ways: Vec<Way>,
    pub refs: Vec<u64>,
    pub classes: ClassDict,
    pub counts: Counts,
}

impl LineChunk {
    pub fn bytes(&self) -> u64 {
        (size_of_val(self.lines.as_slice())
            + size_of_val(self.cuts.as_slice())
            + size_of_val(self.ways.as_slice())
            + size_of_val(self.refs.as_slice())
            + size_of_val(self.xy.as_slice())
            + self.head.len()
            + size_of_val(self.head_ends.as_slice())
            + size_of_val(self.ranged.as_slice())
            + size_of_val(self.ranged_ends.as_slice())
            + self.values.len()
            + size_of_val(self.classes.lens.as_slice())
            + self.classes.bytes.len()) as u64
    }

    #[inline]
    pub fn xy(&self, line: usize) -> &[Pos] {
        let end = self
            .lines
            .get(line + 1)
            .map_or(self.xy.len(), |l| l.start as usize);
        &self.xy[self.lines[line].start as usize..end]
    }

    #[inline]
    pub fn window(&self, line: usize) -> [f64; 2] {
        match self.lines[line].cut {
            NO_CUT => [0.0, 1.0],
            cut => self.cuts[cut as usize].window,
        }
    }

    #[inline]
    pub fn piece(&self, line: usize) -> u32 {
        match self.lines[line].cut {
            NO_CUT => 0,
            cut => self.cuts[cut as usize].piece,
        }
    }

    #[inline]
    pub fn head(&self, row: u32) -> &[u8] {
        let r = row as usize;
        let start = if r == 0 { 0 } else { self.head_ends[r - 1] };
        &self.head[start as usize..self.head_ends[r] as usize]
    }

    #[inline]
    pub fn ranged(&self, row: u32) -> &[RangedRec] {
        let r = row as usize;
        let start = if r == 0 { 0 } else { self.ranged_ends[r - 1] };
        &self.ranged[start as usize..self.ranged_ends[r] as usize]
    }

    #[inline]
    pub fn value(&self, r: &RangedRec) -> &[u8] {
        &self.values[r.value as usize..(r.value + r.len) as usize]
    }
}

// Work file codecs: every Vec as a u64 element count and its bytes, points as deltas; decode copies.
fn put_u64(out: &mut Vec<u8>, v: u64) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put<T: Pod>(out: &mut Vec<u8>, v: &[T]) {
    put_u64(out, v.len() as u64);
    out.extend_from_slice(bytemuck::cast_slice(v));
}

fn put_counts(out: &mut Vec<u8>, c: &Counts) {
    out.extend_from_slice(bytemuck::cast_slice(&c.0));
}

fn put_columns(out: &mut Vec<u8>, columns: &[AttrColumn]) {
    put_u64(out, columns.len() as u64);
    columns.iter().for_each(|c| c.encode(out));
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> &'a [u8] {
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        head
    }

    fn u64(&mut self) -> u64 {
        u64::from_le_bytes(self.take(8).try_into().expect("8 bytes"))
    }

    fn vec<T: Pod>(&mut self) -> Vec<T> {
        let n = self.u64() as usize;
        let mut v = vec![T::zeroed(); n];
        let bytes = self.take(size_of_val(v.as_slice()));
        bytemuck::cast_slice_mut::<T, u8>(&mut v).copy_from_slice(bytes);
        v
    }

    fn counts(&mut self) -> Counts {
        let mut c = Counts::default();
        let bytes = self.take(size_of_val(&c.0));
        bytemuck::cast_slice_mut::<u64, u8>(&mut c.0).copy_from_slice(bytes);
        c
    }

    fn columns(&mut self) -> Vec<AttrColumn> {
        let n = self.u64() as usize;
        (0..n).map(|_| AttrColumn::decode(self)).collect()
    }

    fn classes(&mut self) -> ClassDict {
        ClassDict {
            lens: self.vec(),
            bytes: self.vec(),
            ..ClassDict::default()
        }
    }
}

impl ClassDict {
    fn encode(&self, out: &mut Vec<u8>) {
        put(out, &self.lens);
        put(out, &self.bytes);
    }
}

impl AttrColumn {
    fn encode(&self, out: &mut Vec<u8>) {
        put(out, &self.valid);
        put_u64(out, u64::from(self.len));
        match &self.values {
            AttrValues::Bool(v) => {
                put_u64(out, 0);
                put(out, v);
            }
            AttrValues::Int(v) => {
                put_u64(out, 1);
                put(out, v);
            }
            AttrValues::Float(v) => {
                put_u64(out, 2);
                put(out, v);
            }
            AttrValues::Str { lens, bytes } => {
                put_u64(out, 3);
                put(out, lens);
                put(out, bytes);
            }
            AttrValues::List {
                counts,
                lens,
                bytes,
            } => {
                put_u64(out, 4);
                put(out, counts);
                put(out, lens);
                put(out, bytes);
            }
        }
    }

    fn decode(r: &mut Reader) -> AttrColumn {
        let valid = r.vec();
        let len = r.u64() as u32;
        let values = match r.u64() {
            0 => AttrValues::Bool(r.vec()),
            1 => AttrValues::Int(r.vec()),
            2 => AttrValues::Float(r.vec()),
            3 => AttrValues::Str {
                lens: r.vec(),
                bytes: r.vec(),
            },
            4 => AttrValues::List {
                counts: r.vec(),
                lens: r.vec(),
                bytes: r.vec(),
            },
            tag => unreachable!("attribute column tag {tag}"),
        };
        AttrColumn { valid, len, values }
    }
}

impl Chunk {
    // The chunk and its raw rings (empty when None) as one work file frame.
    pub fn encode(&self, raw: Option<&Raw>, out: &mut Vec<u8>) {
        put(out, &self.features);
        put(out, &self.parts);
        put(out, &self.pieces);
        put(out, &self.interiors);
        put(out, &self.wide);
        put_xy(out, &self.xy);
        put(out, &self.keep);
        put(out, &self.along);
        put_columns(out, &self.attrs);
        put(out, &self.ranges);
        match &self.tuples {
            Some(t) => {
                put_u64(out, 1);
                put_columns(out, &t.columns);
                put_u64(out, u64::from(t.len));
            }
            None => put_u64(out, 0),
        }
        self.classes.encode(out);
        put_counts(out, &self.counts);
        let empty = Raw::default();
        let raw = raw.unwrap_or(&empty);
        put_xy(out, &raw.xy);
        put(out, &raw.ends);
    }

    pub fn decode(bytes: &[u8]) -> (Chunk, Raw) {
        let mut r = Reader(bytes);
        let chunk = Chunk {
            features: r.vec(),
            parts: r.vec(),
            pieces: r.vec(),
            interiors: r.vec(),
            wide: r.vec(),
            xy: get_xy(&mut r.0),
            keep: r.vec(),
            along: r.vec(),
            attrs: r.columns(),
            ranges: r.vec(),
            tuples: match r.u64() {
                0 => None,
                _ => Some(Tuples {
                    columns: r.columns(),
                    len: r.u64() as u32,
                }),
            },
            classes: r.classes(),
            counts: r.counts(),
        };
        let raw = Raw {
            xy: get_xy(&mut r.0),
            ends: r.vec(),
        };
        debug_assert!(r.0.is_empty());
        (chunk, raw)
    }
}

impl LineChunk {
    pub fn encode(&self, out: &mut Vec<u8>) {
        put(out, &self.lines);
        put(out, &self.cuts);
        put_xy(out, &self.xy);
        put(out, &self.head);
        put(out, &self.head_ends);
        put(out, &self.ranged);
        put(out, &self.ranged_ends);
        put(out, &self.values);
        put(out, &self.ways);
        put(out, &self.refs);
        self.classes.encode(out);
        put_counts(out, &self.counts);
    }

    pub fn decode(bytes: &[u8]) -> LineChunk {
        let mut r = Reader(bytes);
        let chunk = LineChunk {
            lines: r.vec(),
            cuts: r.vec(),
            xy: get_xy(&mut r.0),
            head: r.vec(),
            head_ends: r.vec(),
            ranged: r.vec(),
            ranged_ends: r.vec(),
            values: r.vec(),
            ways: r.vec(),
            refs: r.vec(),
            classes: r.classes(),
            counts: r.counts(),
        };
        debug_assert!(r.0.is_empty());
        chunk
    }
}
