use bytemuck::{Pod, Zeroable};
use kiln_core::GersId;

pub(crate) const SHARD_MAGIC: [u8; 8] = *b"KILNSHRD";
pub(crate) const KEEP_MAGIC: [u8; 8] = *b"KILNKEEP";
pub(crate) const VERSION: u32 = 1;

// counts: shard [features, parts, pieces, cells, vertices, interiors]; keep file [parts, pieces, 0..].
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
#[repr(C)]
pub(crate) struct Header {
    pub magic: [u8; 8],
    pub version: u32,
    pub sections: u32,
    pub counts: [u64; 6],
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
    pub const PART_KEEP: u32 = 1;
    pub const PIECE_KEEP: u32 = 2;

    pub const VALID: u32 = 0;
    pub const RANK: u32 = 1;
    pub const VALUES: u32 = 2;
    pub const ITEMS: u32 = 3;
    pub const BYTES: u32 = 4;

    // The tag of section `part` of attribute `attr`.
    pub const fn attr(attr: u32, part: u32) -> u32 {
        0x100 + attr * 8 + part
    }
}

// Rows per rank entry of a sparse column.
pub const RANK_ROWS: u32 = 512;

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
    pub _0: [u8; 3],
}

impl PieceRow {
    // The piece is its whole part: no staircase.
    pub const WHOLE: u8 = 1;
    // Every piece of the feature is in this cell, in adjacent rows.
    pub const LOCAL: u8 = 2;
}

// One row per cell and one closing row: where the cell's pieces, vertices and class runs start.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
#[repr(C)]
pub struct CellRow {
    pub piece: u64,
    pub vertex: u64,
    pub run: u32,
    pub _0: u32,
}

// end: the cell's piece count up to the end of this run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
#[repr(C)]
pub struct ClassRun {
    pub class: u16,
    pub _0: u16,
    pub end: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Pod, Zeroable)]
#[repr(C)]
pub struct InteriorRow {
    pub feature: u32,
    pub part: u32,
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
