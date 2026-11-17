#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use std::cmp::Ordering;

use kiln_core::{ClassCode, ClassKey, DatasetId, GersId, KeepZoom, WorldXY};
use kiln_store::{AttrValue, PartRole, PartRow};

use crate::runs::Record;

// One source feature after map: snapped, cleaned, oriented, unclosed. For a line dataset, one whole
// stroke: id = smallest segment id, one line part, attributes only in `ranges`.
#[derive(Clone, Debug, PartialEq)]
pub struct WholeFeature {
    pub ds: DatasetId,
    pub id: GersId,
    pub class: ClassKey,
    // Points and polygons: index-parallel with the dataset's `attributes`. Lines: empty.
    pub attrs: Vec<Option<AttrValue>>,
    // Lines only.
    pub ranges: Vec<WholeRange>,
    pub facts: Facts,
    pub parts: Vec<WholePart>,
}

// One range of a stroke.
#[derive(Clone, Debug, PartialEq)]
pub struct WholeRange {
    // Stroke-vertex index where the range starts.
    pub start: u32,
    // Index-parallel with the dataset's tuple fields.
    pub values: Vec<Option<AttrValue>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Facts {
    // Geodesic, by spherical excess on lon/lat; 0 for lines and points.
    pub area_m2: f64,
    // Geodesic; 0 for polygons and points.
    pub length_m: f64,
    // 62-bit Hilbert index of the first vertex of the first part.
    pub tiebreak: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WholePart {
    pub role: PartRole,
    // Part index of this part's outer ring, as in PartRow.
    pub polygon: u32,
    pub xy: Vec<WorldXY>,
    // Part presence and per-vertex keep-zooms; empty until computed (shape, or `whole_features`).
    pub keep: Option<KeepZoom>,
    pub vertex_keep: Vec<KeepZoom>,
}

// One segment of a shared-dataset ring; `a < b`. Sorted by (ds, a, b).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct SegmentRec {
    pub ds: u8,
    pub a: WorldXY,
    pub b: WorldXY,
    pub id: GersId,
    // Row in the dataset's whole-feature run.
    pub feature: u64,
    pub part: u32,
    // Index of the segment's first vertex in the part.
    pub index: u32,
}

// Sorted by (ds, feature, part, index).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct JunctionMark {
    pub ds: u8,
    pub feature: u64,
    pub part: u32,
    pub index: u32,
}

// One piece for the store; field order is the sort key (ds, level, hilbert, class, tiebreak, id, part, offset).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct PieceRec {
    pub ds: u8,
    pub level: u8,
    pub hilbert: u64,
    pub class: ClassCode,
    pub tiebreak: u64,
    pub id: GersId,
    pub part: u32,
    pub offset: u32,
    pub left: u16,
    pub right: u16,
    // [left staircase][inside][right staircase], world grid.
    pub xy: Vec<WorldXY>,
    pub keep: Vec<KeepZoom>,
    // Line datasets: stroke-vertex index per vertex. Empty otherwise.
    pub index: Vec<u32>,
}

// One interior node record; field order is the sort key.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct InteriorRec {
    pub ds: u8,
    pub level: u8,
    pub hilbert: u64,
    pub tiebreak: u64,
    pub id: GersId,
    // The outer ring.
    pub part: u32,
}

// One feature row for the store; ordered by (ds, tiebreak, id) only, so `merge` dedupes by id.
#[derive(Clone, Debug)]
pub(crate) struct FeatureRec {
    pub ds: u8,
    pub tiebreak: u64,
    pub id: GersId,
    pub class: ClassCode,
    pub area_m2: f64,
    pub length_m: f64,
    pub parts: Vec<PartRow>,
    // Line datasets; merge dedupes tuples.
    pub ranges: Vec<WholeRange>,
    // Points and polygons only.
    pub attrs: Vec<Option<AttrValue>>,
}

// A source line for strokes; ordered by (ds, join_cell, id) only.
#[derive(Clone, Debug)]
pub(crate) struct LineRec {
    pub ds: u8,
    // Hilbert index at stroke_join_level of the first vertex.
    pub join_cell: u64,
    pub id: GersId,
    pub class: ClassCode,
    // Index-parallel with the dataset's `attributes`; they become whole-segment tuple values.
    pub attrs: Vec<Option<AttrValue>>,
    // Range attribute values as read, with their linear-reference extent.
    pub ranged: Vec<RangedValue>,
    pub xy: Vec<WorldXY>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RangedValue {
    // Index into the dataset's `range_attributes`.
    pub attr: u16,
    // Fraction of the line's cos-latitude-scaled length; None = the whole line.
    pub between: Option<[f64; 2]>,
    pub value: AttrValue,
}

impl FeatureRec {
    fn key(&self) -> (u8, u64, GersId) {
        (self.ds, self.tiebreak, self.id)
    }
}

impl PartialEq for FeatureRec {
    fn eq(&self, other: &Self) -> bool {
        self.key() == other.key()
    }
}

impl Eq for FeatureRec {}

impl PartialOrd for FeatureRec {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for FeatureRec {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key().cmp(&other.key())
    }
}

impl LineRec {
    fn key(&self) -> (u8, u64, GersId) {
        (self.ds, self.join_cell, self.id)
    }
}

impl PartialEq for LineRec {
    fn eq(&self, other: &Self) -> bool {
        self.key() == other.key()
    }
}

impl Eq for LineRec {}

impl PartialOrd for LineRec {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for LineRec {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key().cmp(&other.key())
    }
}

impl Record for WholeFeature {
    fn encode(&self, out: &mut Vec<u8>) {
        todo!()
    }

    fn decode(input: &mut &[u8]) -> std::io::Result<Self> {
        todo!()
    }
}

impl Record for SegmentRec {
    fn encode(&self, out: &mut Vec<u8>) {
        todo!()
    }

    fn decode(input: &mut &[u8]) -> std::io::Result<Self> {
        todo!()
    }
}

impl Record for JunctionMark {
    fn encode(&self, out: &mut Vec<u8>) {
        todo!()
    }

    fn decode(input: &mut &[u8]) -> std::io::Result<Self> {
        todo!()
    }
}

impl Record for PieceRec {
    fn encode(&self, out: &mut Vec<u8>) {
        todo!()
    }

    fn decode(input: &mut &[u8]) -> std::io::Result<Self> {
        todo!()
    }
}

impl Record for InteriorRec {
    fn encode(&self, out: &mut Vec<u8>) {
        todo!()
    }

    fn decode(input: &mut &[u8]) -> std::io::Result<Self> {
        todo!()
    }
}

impl Record for FeatureRec {
    fn encode(&self, out: &mut Vec<u8>) {
        todo!()
    }

    fn decode(input: &mut &[u8]) -> std::io::Result<Self> {
        todo!()
    }
}

impl Record for LineRec {
    fn encode(&self, out: &mut Vec<u8>) {
        todo!()
    }

    fn decode(input: &mut &[u8]) -> std::io::Result<Self> {
        todo!()
    }
}
