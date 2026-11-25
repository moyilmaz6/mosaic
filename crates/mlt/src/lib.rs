// The tile format is private to this crate: callers lend a unit's buffers and get one layer frame.

mod encode;
mod fsst;
mod pfor;
#[cfg(test)]
mod tests;

use std::ops::Range;

pub use encode::{EncodeScratch, encode_layer};
use kiln_core::GridXY;

// One unit as the bake leaves it, vertices in tile extent units. Features are read in `order`;
// geometry and attribute rows are indexed by feature, not by position in `order`.
#[derive(Clone, Copy, Debug)]
pub struct LayerView<'a> {
    pub name: &'a str,
    pub extent: u32,
    pub order: &'a [u32],
    // A non-null id per feature, below 2^53; None writes no id column.
    pub ids: Option<&'a [u64]>,
    pub geometry: Geometry<'a>,
    pub attrs: &'a [AttrView<'a>],
}

#[derive(Clone, Copy, Debug)]
pub enum Geometry<'a> {
    Polygons(Polygons<'a>),
    // One vertex per feature.
    Points(&'a [GridXY]),
    Lines(Lines<'a>),
}

// feature -> lines -> xy.
#[derive(Clone, Copy, Debug)]
pub struct Lines<'a> {
    pub features: &'a [Range<u32>],
    pub lines: &'a [Range<u32>],
    pub xy: &'a [GridXY],
}

// feature -> polygons -> rings (first outer, unclosed and wound) -> xy.
#[derive(Clone, Copy, Debug)]
pub struct Polygons<'a> {
    pub features: &'a [Range<u32>],
    pub polygons: &'a [Range<u32>],
    pub rings: &'a [Range<u32>],
    pub xy: &'a [GridXY],
}

// One output attribute: a present bit and a value word per feature; a column with no value in the
// unit is left out of the frame.
#[derive(Clone, Copy, Debug)]
pub struct AttrView<'a> {
    pub name: &'a str,
    pub ty: OutType,
    pub present: &'a [u64],
    // Bool: 0 or 1; I64: the bits of the i64, written as INT_32 when the unit's values all fit;
    // F64: the bits of the f64; F32: the f64 bits of a value already rounded to f32; Str: a code into `dict`.
    pub values: &'a [u64],
    // Str: code -> range of `bytes`; one entry per distinct string.
    pub dict: &'a [Range<u32>],
    pub bytes: &'a [u8],
}

// The type of an output attribute column.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutType {
    Bool,
    I64,
    F64,
    F32,
    Str,
}

impl OutType {
    // The field type of TileJSON `vector_layers`.
    pub fn field_type(self) -> &'static str {
        match self {
            OutType::Bool => "Boolean",
            OutType::I64 | OutType::F64 | OutType::F32 => "Number",
            OutType::Str => "String",
        }
    }
}
