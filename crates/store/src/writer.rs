#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use std::ops::Range;
use std::path::{Path, PathBuf};

use kiln_core::report::Run;
use kiln_core::{ClassCode, DatasetId, FeatureRef, GersId, KeepZoom, Node, WorldXY};
use kiln_settings::Limits;

use crate::{AttrValue, ManifestBase, PartRow, RangeRow, Result};

// Takes world-grid positions and logical rows; I/O errors surface at `finish`.
pub struct StoreWriter {
    dir: PathBuf,
}

impl StoreWriter {
    // Merge: a new store.
    pub fn create(dir: &Path, base: ManifestBase) -> Result<StoreWriter> {
        todo!()
    }

    // Derive: replaces every row of read levels 0..P, every part keep, low_levels and limits.
    pub fn levels(dir: &Path, low_levels: u8, limits: Limits) -> Result<StoreWriter> {
        todo!()
    }

    // Rows in (tiebreak, id) order per dataset.
    pub fn feature(&mut self, ds: DatasetId, row: &FeatureIn) -> FeatureRef {
        todo!()
    }

    pub fn tuple(&mut self, ds: DatasetId, row: &TupleIn) -> u32 {
        todo!()
    }

    pub fn part_keep(&mut self, ds: DatasetId, f: FeatureRef, part: u32, keep: KeepZoom) {
        todo!()
    }

    // Cells in (read_level, level, hilbert, dataset) order; pieces sorted as the store keeps them.
    // `index`: line datasets only, the stroke-vertex index per vertex; empty otherwise.
    pub fn cell(
        &mut self,
        key: CellKey,
        pieces: &[PieceIn],
        xy: &[WorldXY],
        keep: &[KeepZoom],
        index: &[u32],
        interiors: &[InteriorIn],
    ) {
        todo!()
    }

    // Content hashes, tree and manifest (engine_build = run.build()); returns the Merkle root.
    pub fn finish(self, run: &mut Run) -> Result<u128> {
        todo!()
    }
}

// One stored cell: rows of read level `read_level` in the cell of `node`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CellKey {
    pub read_level: u8,
    pub node: Node,
    pub ds: DatasetId,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FeatureIn {
    pub id: GersId,
    pub class: ClassCode,
    pub tiebreak: u64,
    pub area_m2: f64,
    pub length_m: f64,
    // Every part, whatever its keep.
    pub parts: Vec<PartRow>,
    // Line datasets only.
    pub ranges: Vec<RangeRow>,
    // Points and polygons: index-parallel with the dataset's `attributes`. Lines: empty.
    pub attrs: Vec<Option<AttrValue>>,
}

// Index-parallel with the dataset's tuple fields (DatasetSettings::tuple_fields).
#[derive(Clone, Debug, PartialEq)]
pub struct TupleIn {
    pub values: Vec<Option<AttrValue>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PieceIn {
    pub feature: FeatureRef,
    pub part: u32,
    pub class: ClassCode,
    pub offset: u32,
    pub left: u16,
    pub right: u16,
    // Indexes the cell's `xy` / `keep` (and `index` for lines).
    pub xy: Range<u32>,
}

// Sits in the cell of its own node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InteriorIn {
    pub feature: FeatureRef,
    // The outer ring.
    pub part: u32,
}
