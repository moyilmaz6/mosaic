#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use std::ops::Range;
use std::path::{Path, PathBuf};

use kiln_core::{
    BASE_LEVEL, ClassCode, DatasetId, FeatureRef, Frame, GersId, GridXY, KeepZoom, Node,
};

use crate::{Manifest, PartRow, RangeRow, Result, Value};

pub struct Store {
    dir: PathBuf,
    manifest: Manifest,
}

// Cells of one dataset in a Hilbert range at `level`, holding the rows of read level `read_level`
// (pieces only when level == read_level; interior records at any level <= read_level).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct CellRange {
    pub read_level: u8,
    pub level: u8,
    pub h: Range<u64>,
    pub ds: DatasetId,
}

impl Store {
    pub fn open(dir: &Path) -> Result<Store> {
        todo!()
    }

    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    // z if z <= P, else BASE_LEVEL.
    pub fn read_level(&self, z: u8) -> u8 {
        if z <= self.manifest.low_levels {
            z
        } else {
            BASE_LEVEL
        }
    }

    // Appends every non-empty cell of the range, rebased onto `frame` (no wrap: the frame picks the world copy).
    pub fn read(&self, cells: &CellRange, frame: Frame, out: &mut Batch) {
        todo!()
    }

    // Index rows of the non-empty cells, in Hilbert order; for planning and keys without reading pieces.
    pub fn cells(&self, cells: &CellRange) -> impl Iterator<Item = CellEntry> + '_ {
        std::iter::from_fn(|| todo!())
    }

    pub fn feature(&self, ds: DatasetId, f: FeatureRef) -> FeatureView<'_> {
        FeatureView {
            store: self,
            ds,
            row: f.0,
        }
    }

    pub fn tuple(&self, ds: DatasetId, t: u32) -> TupleView<'_> {
        TupleView {
            store: self,
            ds,
            row: t,
        }
    }

    // Merkle node hash of (level, cell) over every read level; None when the node holds nothing.
    pub fn tree_hash(&self, n: Node) -> Option<u128> {
        todo!()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellEntry {
    pub node: Node,
    pub hash: u128,
    pub pieces: u32,
    pub interiors: u32,
    pub vertices: u64,
}

// One thread's reusable read buffer; `clear` keeps capacity.
#[derive(Clone, Debug, Default)]
pub struct Batch {
    pub cells: Vec<CellInfo>,
    pub pieces: Vec<Piece>,
    pub interiors: Vec<Interior>,
    // Index-parallel.
    pub xy: Vec<GridXY>,
    pub keep: Vec<KeepZoom>,
    // Line datasets: the stroke-vertex index of each vertex, index-parallel with xy. Empty for other kinds.
    pub index: Vec<u32>,
}

impl Batch {
    pub fn clear(&mut self) {
        self.cells.clear();
        self.pieces.clear();
        self.interiors.clear();
        self.xy.clear();
        self.keep.clear();
        self.index.clear();
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CellInfo {
    pub node: Node,
    pub ds: DatasetId,
    pub hash: u128,
    // Index Batch.pieces and Batch.interiors.
    pub pieces: Range<u32>,
    pub interiors: Range<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub feature: FeatureRef,
    pub part: u32,
    pub class: ClassCode,
    // Part-vertex index of the first vertex after the left staircase (PLAN 2.5).
    pub offset: u32,
    pub left: u16,
    pub right: u16,
    // Indexes Batch.xy / Batch.keep (and Batch.index for lines).
    pub xy: Range<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interior {
    pub node: Node,
    pub feature: FeatureRef,
    // The outer ring.
    pub part: u32,
}

#[derive(Clone, Copy)]
pub struct FeatureView<'a> {
    store: &'a Store,
    ds: DatasetId,
    row: u64,
}

impl<'a> FeatureView<'a> {
    pub fn id(&self) -> GersId {
        todo!()
    }

    pub fn class(&self) -> ClassCode {
        todo!()
    }

    pub fn tiebreak(&self) -> u64 {
        todo!()
    }

    pub fn area_m2(&self) -> f64 {
        todo!()
    }

    pub fn length_m(&self) -> f64 {
        todo!()
    }

    pub fn part_count(&self) -> u32 {
        todo!()
    }

    pub fn part(&self, i: u32) -> PartRow {
        todo!()
    }

    // Zero for datasets that are not lines.
    pub fn range_count(&self) -> u32 {
        todo!()
    }

    pub fn range(&self, i: u32) -> RangeRow {
        todo!()
    }

    // A tuple of this feature's dataset, as named by RangeRow::tuple.
    pub fn tuple(&self, t: u32) -> TupleView<'a> {
        self.store.tuple(self.ds, t)
    }

    // Points and polygons only (lines keep attributes in tuples). None when null; panics on an unlisted path.
    pub fn attr(&self, path: &str) -> Option<Value<'a>> {
        todo!()
    }
}

#[derive(Clone, Copy)]
pub struct TupleView<'a> {
    store: &'a Store,
    ds: DatasetId,
    row: u32,
}

impl<'a> TupleView<'a> {
    // `path` is a tuple field, e.g. "names.primary" or "road_flags.whole"; None when null.
    pub fn attr(&self, path: &str) -> Option<Value<'a>> {
        todo!()
    }
}
