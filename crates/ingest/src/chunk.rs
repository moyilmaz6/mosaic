use std::collections::HashMap;
use std::mem::size_of_val;

use bytemuck::{Pod, Zeroable};
use kiln_core::{Counts, KeepZoom, Pos};
use kiln_settings::AttrKind;
use kiln_store::RangeRow;

use crate::attrs::AttrPath;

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
// source_part: a stroke's source part; with id and tiebreak it names the feature.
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
    pub _0: [u16; 3],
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
    pub flags: u16,
    pub bbox: [i16; 4],
}

impl PieceDesc {
    // The piece is its whole part: no staircase.
    pub const WHOLE: u16 = 1;
    // Every piece of the feature is in this cell.
    pub const LOCAL: u16 = 2;
}

// key: the node's first z13 Hilbert index << 8 | its level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
#[repr(C)]
pub(crate) struct InteriorDesc {
    pub key: u64,
    pub local: u32,
    pub part: u32,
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
#[derive(Debug)]
pub(crate) struct AttrColumn {
    pub valid: Vec<u64>,
    pub len: u32,
    pub values: AttrValues,
}

// Lists hold item counts; a map is a list of key, value pairs (its count is the pair count).
#[derive(Debug)]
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
            + size_of_val(self.classes.lens.as_slice())
            + self.classes.bytes.len()
            + attrs) as u64
    }
}

// One part of a source line for strokes; its vertices run from `start` to the next line's start.
// row: the source row in the chunk, whose head and ranged values every part shares. join: z8 Hilbert index of the first vertex.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
#[repr(C)]
pub(crate) struct LineRec {
    pub id: [u64; 2],
    pub start: u32,
    pub source_part: u32,
    pub row: u32,
    pub join: u32,
    pub class: u16,
    pub _0: [u16; 3],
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

// One row group's lines for one line dataset, flat; per source row the tuple head (its `attributes` field bytes) and its ranged values.
#[derive(Debug, Default)]
pub(crate) struct LineChunk {
    pub lines: Vec<LineRec>,
    pub xy: Vec<Pos>,
    pub head: Vec<u8>,
    pub head_ends: Vec<u32>,
    pub ranged: Vec<RangedRec>,
    pub ranged_ends: Vec<u32>,
    pub values: Vec<u8>,
    pub classes: ClassDict,
    pub counts: Counts,
}

impl LineChunk {
    #[inline]
    pub fn xy(&self, line: usize) -> &[Pos] {
        let end = self
            .lines
            .get(line + 1)
            .map_or(self.xy.len(), |l| l.start as usize);
        &self.xy[self.lines[line].start as usize..end]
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
