use bytemuck::{Pod, Zeroable};
use kiln_core::GersId;

pub(crate) const SHARD_MAGIC: [u8; 8] = *b"KILNSHRD";
pub(crate) const KEEP_MAGIC: [u8; 8] = *b"KILNKEEP";
pub(crate) const VERSION: u32 = 7;

// counts: shard [features, parts, pieces, cells, vertices, interiors, ranges, tuples]; keep file [parts, pieces, blocks, 0..].
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
#[repr(C)]
pub(crate) struct Header {
    pub magic: [u8; 8],
    pub version: u32,
    pub sections: u32,
    pub counts: [u64; 8],
}

// offset and len in bytes from the start of the file; offset is 8-byte aligned.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
#[repr(C)]
pub(crate) struct Section {
    pub tag: u32,
    pub _0: u32,
    pub offset: u64,
    pub len: u64,
}

pub(crate) mod tag {
    pub const FEATURES: u32 = 1;
    pub const PARTS: u32 = 2;
    pub const PIECES: u32 = 3;
    pub const BBOX: u32 = 4;
    pub const CELL_KEYS: u32 = 5;
    pub const CELLS: u32 = 6;
    pub const RUNS: u32 = 7;
    pub const XY: u32 = 8;
    pub const KEEP: u32 = 9;
    pub const INTERIOR_KEYS: u32 = 10;
    pub const INTERIORS: u32 = 11;
    pub const CLASSES: u32 = 12;
    pub const CLASS_BYTES: u32 = 13;
    pub const BLOCK_BBOX: u32 = 14;
    pub const FIRST_RANGE: u32 = 15;
    pub const RANGES: u32 = 16;
    pub const WIDE: u32 = 17;
    pub const ALONG: u32 = 18;
    pub const PART_KEEP: u32 = 1;
    pub const PIECE_KEEP: u32 = 2;
    pub const BLOCK_KEEP: u32 = 3;

    pub const VALID: u32 = 0;
    pub const RANK: u32 = 1;
    pub const VALUES: u32 = 2;
    pub const ITEMS: u32 = 3;
    pub const BYTES: u32 = 4;

    // The tag of section `part` of attribute `attr`.
    pub const fn attr(attr: u32, part: u32) -> u32 {
        0x100 + attr * 8 + part
    }

    // The tag of section `part` of tuple field `field`; above every attribute tag.
    pub const fn tuple(field: u32, part: u32) -> u32 {
        0x10_0000 + field * 8 + part
    }
}

// Rows per rank entry of a sparse column.
pub const RANK_ROWS: u32 = 512;

// Ordinary pieces per block row: a run's ordinary pieces have ceil(n / BLOCK) block rows, each the
// union of its pieces' boxes and their smallest piece keep; a cell's rows follow its runs in order.
pub const BLOCK: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartRole {
    Outer = 0,
    Inner = 1,
    Line = 2,
    Point = 3,
}

// One row per feature and one closing row: part count = next first_part - first_part. id: low word first.
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
#[repr(C)]
pub struct FeatureRow {
    pub id: [u64; 2],
    pub tiebreak: u64,
    pub fact: f64,
    pub first_part: u32,
    pub class: u16,
    pub _0: u16,
}

impl FeatureRow {
    #[inline]
    pub fn id(&self) -> GersId {
        GersId(u128::from(self.id[0]) | u128::from(self.id[1]) << 64)
    }
}

// polygon: part index (within the feature) of this part's outer ring.
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
#[repr(C)]
pub struct PartRow {
    pub size: f64,
    pub polygon: u32,
    pub role: u8,
    pub _0: [u8; 3],
}

impl PartRow {
    #[inline]
    pub fn role(&self) -> PartRole {
        match self.role {
            0 => PartRole::Outer,
            1 => PartRole::Inner,
            2 => PartRole::Line,
            _ => PartRole::Point,
        }
    }
}

// feature: row in the shard; part: within the feature; vertex: start within the cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
#[repr(C)]
pub struct PieceRow {
    pub feature: u32,
    pub part: u32,
    pub offset: u32,
    pub vertex: u32,
    pub left: u16,
    pub right: u16,
    pub flags: u8,
    // A ring's `winding_at` the north-west corner of its cell; 0 for lines and points.
    pub corner: i8,
    pub _0: [u8; 2],
}

impl PieceRow {
    // The piece is its whole part: no staircase.
    pub const WHOLE: u8 = 1;
    // Every piece of the feature is in this cell, in adjacent rows.
    pub const LOCAL: u8 = 2;
}

// A stretch of a stroke from stroke vertex `start` (stored numbering) to the next range's start, with tuple row `tuple`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
#[repr(C)]
pub struct RangeRow {
    pub start: u32,
    pub tuple: u32,
}

// One row per cell and one closing row: where the cell's pieces, vertices, class runs and block rows start.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
#[repr(C)]
pub struct CellRow {
    pub piece: u64,
    pub vertex: u64,
    pub run: u32,
    pub block: u32,
}

// A run's ordinary pieces (every piece of the feature is a whole ring of this cell) come first, then
// the rest; ordinary and end: the cell's piece count up to the end of each.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
#[repr(C)]
pub struct ClassRun {
    pub class: u16,
    pub _0: u16,
    pub ordinary: u32,
    pub end: u32,
}

// The box of every stored vertex of a feature with a piece outside `PieceRow::LOCAL`, inclusive; rows by feature.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
#[repr(C)]
pub struct WideRow {
    pub feature: u32,
    pub lo: [u32; 2],
    pub hi: [u32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
#[repr(C)]
pub struct InteriorRow {
    pub feature: u32,
    pub part: u32,
    // The ring's `winding_at` inside the node; never 0.
    pub winding: i8,
    pub _0: [u8; 3],
}

// (start, len) of subtype and class in the class bytes; len `ClassEntry::NONE` is an absent value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
#[repr(C)]
pub struct ClassEntry {
    pub subtype: [u32; 2],
    pub class: [u32; 2],
}

impl ClassEntry {
    pub const NONE: u32 = u32::MAX;
}
