// The tile format is private to this crate: callers lend a unit's buffers and get one layer frame.

mod encode;

use std::ops::Range;

pub use encode::{EncodeScratch, encode_layer};
use kiln_core::GridXY;

// One polygon unit as the bake leaves it: rings unclosed and wound, vertices in tile extent units.
// Features are read in `order`; attribute rows are indexed by feature, not by position in `order`.
#[derive(Clone, Copy, Debug)]
pub struct LayerView<'a> {
    pub name: &'a str,
    pub extent: u32,
    pub order: &'a [u32],
    // feature -> polygons -> rings (first outer) -> xy.
    pub features: &'a [Range<u32>],
    pub polygons: &'a [Range<u32>],
    pub rings: &'a [Range<u32>],
    pub xy: &'a [GridXY],
    pub attrs: &'a [AttrView<'a>],
}

// One output attribute: a present bit and a value word per feature; a column with no value in the
// unit is left out of the frame.
#[derive(Clone, Copy, Debug)]
pub struct AttrView<'a> {
    pub name: &'a str,
    pub ty: OutType,
    pub present: &'a [u64],
    // Bool: 0 or 1; I64: the bits of the i64; F64: the bits of the f64; Str: a code into `dict`.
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
    Str,
}

impl OutType {
    // The field type of TileJSON `vector_layers`.
    pub fn field_type(self) -> &'static str {
        match self {
            OutType::Bool => "Boolean",
            OutType::I64 | OutType::F64 => "Number",
            OutType::Str => "String",
        }
    }
}
