use std::mem::size_of_val;

use bytemuck::{Pod, Zeroable};
use kiln_core::{Counts, KeepZoom, Pos};
use kiln_settings::AttrKind;

use crate::plan::MappedDataset;

// One row group's output for one dataset, flat arrays written by copy and read by cast; a feature's handle is (unit, local).
#[derive(Debug)]
pub(crate) struct Chunk {
    pub dataset: u8,
    pub unit: u32,
    pub features: Vec<FeatDesc>,
    pub parts: Vec<PartDesc>,
    pub pieces: Vec<PieceDesc>,
    pub interiors: Vec<InteriorDesc>,
    pub xy: Vec<Pos>,
    pub keep: Vec<KeepZoom>,
    // One per listed attribute, in settings order; values of the features in order.
    pub attrs: Vec<AttrColumn>,
    pub classes: ClassDict,
    pub counts: Counts,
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
    pub class: u16,
    pub flags: u16,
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
}

impl ClassDict {
    pub const NONE: u32 = u32::MAX;

    // The code of a key, added when new; None past u16 codes.
    pub fn code(&mut self, key: [Option<&[u8]>; 2]) -> Option<u16> {
        let mut at = 0;
        for (code, lens) in self.lens.iter().enumerate() {
            let mut same = true;
            for (want, &len) in key.iter().zip(lens) {
                let have = (len != Self::NONE).then(|| {
                    let b = &self.bytes[at..at + len as usize];
                    at += len as usize;
                    b
                });
                same &= have == *want;
            }
            if same {
                return u16::try_from(code).ok();
            }
        }
        let code = u16::try_from(self.lens.len())
            .ok()
            .filter(|&c| c < u16::MAX)?;
        self.lens
            .push(key.map(|k| k.map_or(Self::NONE, |b| b.len() as u32)));
        for b in key.into_iter().flatten() {
            self.bytes.extend_from_slice(b);
        }
        Some(code)
    }
}

impl Chunk {
    pub fn new(ds: &MappedDataset, unit: u32, rows: usize, vertices: usize) -> Chunk {
        let words = rows.div_ceil(64);
        let attrs = ds
            .attrs
            .iter()
            .map(|a| AttrColumn {
                valid: Vec::with_capacity(words),
                len: 0,
                values: match a.kind {
                    AttrKind::Bool => AttrValues::Bool(Vec::with_capacity(words)),
                    AttrKind::Int => AttrValues::Int(Vec::new()),
                    AttrKind::Float => AttrValues::Float(Vec::new()),
                    AttrKind::String => AttrValues::Str {
                        lens: Vec::new(),
                        bytes: Vec::new(),
                    },
                    AttrKind::StringList
                    | AttrKind::StringMap
                    | AttrKind::Flags
                    | AttrKind::RulesInt
                    | AttrKind::RulesString => AttrValues::List {
                        counts: Vec::new(),
                        lens: Vec::new(),
                        bytes: Vec::new(),
                    },
                },
            })
            .collect();
        Chunk {
            dataset: ds.code,
            unit,
            features: Vec::with_capacity(rows),
            parts: Vec::with_capacity(rows),
            pieces: Vec::with_capacity(rows),
            interiors: Vec::new(),
            xy: Vec::with_capacity(vertices),
            keep: Vec::with_capacity(vertices),
            attrs,
            classes: ClassDict::default(),
            counts: Counts::default(),
        }
    }

    pub fn bytes(&self) -> u64 {
        let attrs: usize = self
            .attrs
            .iter()
            .map(|a| {
                size_of_val(a.valid.as_slice())
                    + match &a.values {
                        AttrValues::Bool(v) => size_of_val(v.as_slice()),
                        AttrValues::Int(v) => size_of_val(v.as_slice()),
                        AttrValues::Float(v) => size_of_val(v.as_slice()),
                        AttrValues::Str { lens, bytes } => {
                            size_of_val(lens.as_slice()) + bytes.len()
                        }
                        AttrValues::List {
                            counts,
                            lens,
                            bytes,
                        } => {
                            size_of_val(counts.as_slice())
                                + size_of_val(lens.as_slice())
                                + bytes.len()
                        }
                    }
            })
            .sum();
        (size_of_val(self.features.as_slice())
            + size_of_val(self.parts.as_slice())
            + size_of_val(self.pieces.as_slice())
            + size_of_val(self.interiors.as_slice())
            + size_of_val(self.xy.as_slice())
            + size_of_val(self.keep.as_slice())
            + size_of_val(self.classes.lens.as_slice())
            + self.classes.bytes.len()
            + attrs) as u64
    }
}
