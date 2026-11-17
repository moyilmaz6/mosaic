use std::collections::BTreeMap;
use std::ops::Range;
use std::path::Path;

use bytemuck::Pod;
use kiln_core::{
    BASE_LEVEL, ClassCode, DatasetId, FeatureRef, Frame, GRID_SHIFT, GeomKind, GersId, GridXY,
    KeepZoom, Node,
};
use kiln_settings::{AttrKind, DatasetSettings};

use crate::attrs::AttrTable;
use crate::columns::{Column, format_err};
use crate::manifest::{self, DatasetManifest, FORMAT};
use crate::{Manifest, PartRole, PartRow, RangeRow, Result, Value};

pub(crate) struct Index {
    pub(crate) read_level: Column<u8>,
    pub(crate) level: Column<u8>,
    pub(crate) hilbert: Column<u64>,
    pub(crate) dataset: Column<u8>,
    pub(crate) piece_start: Column<u64>,
    pub(crate) piece_count: Column<u32>,
    pub(crate) interior_start: Column<u64>,
    pub(crate) interior_count: Column<u32>,
    pub(crate) vertex_count: Column<u64>,
    pub(crate) hash: Column<u128>,
}

impl Index {
    fn open(root: &Path) -> Result<Index> {
        let dir = root.join("index");
        let index = Index {
            read_level: Column::open(&dir.join("read_level.u8"))?,
            level: Column::open(&dir.join("level.u8"))?,
            hilbert: Column::open(&dir.join("hilbert.u64"))?,
            dataset: Column::open(&dir.join("dataset.u8"))?,
            piece_start: Column::open(&dir.join("piece_start.u64"))?,
            piece_count: Column::open(&dir.join("piece_count.u32"))?,
            interior_start: Column::open(&dir.join("interior_start.u64"))?,
            interior_count: Column::open(&dir.join("interior_count.u32"))?,
            vertex_count: Column::open(&dir.join("vertex_count.u64"))?,
            hash: Column::open_or_absent(&dir.join("hash.u128"))?,
        };
        let n = index.len();
        let sizes = [
            index.level.len(),
            index.hilbert.len(),
            index.dataset.len(),
            index.piece_start.len(),
            index.piece_count.len(),
            index.interior_start.len(),
            index.interior_count.len(),
            index.vertex_count.len(),
        ];
        if sizes.iter().any(|&len| len != n) || (index.hash.len() != 0 && index.hash.len() != n) {
            return Err(format_err(&dir, "index columns differ in length"));
        }
        Ok(index)
    }

    pub(crate) fn len(&self) -> usize {
        self.read_level.len()
    }

    pub(crate) fn node(&self, i: usize) -> Node {
        Node::from_hilbert(self.level.as_slice()[i], self.hilbert.as_slice()[i])
    }

    // First row not below (read level, level, hilbert).
    fn lower_bound(&self, read_level: u8, level: u8, h: u64) -> usize {
        let (rl, lv, hb) = (
            self.read_level.as_slice(),
            self.level.as_slice(),
            self.hilbert.as_slice(),
        );
        first_not(rl.len(), |i| (rl[i], lv[i], hb[i]) < (read_level, level, h))
    }
}

// The first index in 0..len for which `below` is false, given that it is true for a prefix.
fn first_not(len: usize, below: impl Fn(usize) -> bool) -> usize {
    let (mut lo, mut hi) = (0, len);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if below(mid) {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

pub(crate) struct CellTables {
    pub(crate) piece_feature: Column<u64>,
    pub(crate) piece_part: Column<u32>,
    pub(crate) piece_class: Column<u16>,
    pub(crate) piece_offset: Column<u32>,
    pub(crate) piece_left: Column<u16>,
    pub(crate) piece_right: Column<u16>,
    pub(crate) piece_vertex_start: Column<u64>,
    pub(crate) vertex_x: Column<u32>,
    pub(crate) vertex_y: Column<u32>,
    pub(crate) vertex_keep: Column<i16>,
    pub(crate) vertex_index: Column<u32>,
    pub(crate) interior_feature: Column<u64>,
    pub(crate) interior_part: Column<u32>,
}

fn col<T: Pod>(dir: &Path, rel: &str) -> Result<Column<T>> {
    Column::open(&dir.join(rel))
}

fn line_col<T: Pod>(dir: &Path, rel: &str, kind: GeomKind) -> Result<Column<T>> {
    if kind == GeomKind::Line {
        col(dir, rel)
    } else {
        Ok(Column::absent())
    }
}

impl CellTables {
    fn open(dir: &Path, kind: GeomKind) -> Result<CellTables> {
        Ok(CellTables {
            piece_feature: col(dir, "piece/feature.u64")?,
            piece_part: col(dir, "piece/part.u32")?,
            piece_class: col(dir, "piece/class.u16")?,
            piece_offset: col(dir, "piece/offset.u32")?,
            piece_left: col(dir, "piece/left.u16")?,
            piece_right: col(dir, "piece/right.u16")?,
            piece_vertex_start: col(dir, "piece/vertex_start.u64")?,
            vertex_x: col(dir, "vertex/x.u32")?,
            vertex_y: col(dir, "vertex/y.u32")?,
            vertex_keep: col(dir, "vertex/keep.i16")?,
            vertex_index: line_col(dir, "vertex/index.u32", kind)?,
            interior_feature: col(dir, "interior/feature.u64")?,
            interior_part: col(dir, "interior/part.u32")?,
        })
    }
}

pub(crate) struct RowTables {
    pub(crate) id: Column<u128>,
    pub(crate) class: Column<u16>,
    pub(crate) tiebreak: Column<u64>,
    pub(crate) area_m2: Column<f64>,
    pub(crate) length_m: Column<f64>,
    pub(crate) first_part: Column<u64>,
    pub(crate) part_count: Column<u32>,
    pub(crate) first_range: Column<u64>,
    pub(crate) range_count: Column<u32>,
    pub(crate) attrs: AttrTable,
    pub(crate) part_keep: Column<i16>,
    pub(crate) part_role: Column<u8>,
    pub(crate) part_polygon: Column<u32>,
    pub(crate) part_size: Column<f64>,
    pub(crate) range_start: Column<u32>,
    pub(crate) range_tuple: Column<u32>,
    pub(crate) tuples: AttrTable,
}

type Fields = Vec<(String, AttrKind)>;

// Feature attributes (points, polygons) and tuple fields (lines) of a dataset.
pub(crate) fn attr_fields(d: &DatasetManifest, kind: GeomKind) -> (Fields, Fields) {
    if kind == GeomKind::Line {
        let settings = DatasetSettings {
            attributes: d.attributes.clone(),
            range_attributes: d.range_attributes.clone(),
        };
        (Vec::new(), settings.tuple_fields(kind))
    } else {
        let fields = d.attributes.iter().map(|a| (a.path.clone(), a.kind));
        (fields.collect(), Vec::new())
    }
}

impl RowTables {
    fn open(
        dir: &Path,
        keep: Option<&Path>,
        kind: GeomKind,
        d: &DatasetManifest,
    ) -> Result<RowTables> {
        let (feature_fields, tuple_fields) = attr_fields(d, kind);
        Ok(RowTables {
            id: col(dir, "feature/id.u128")?,
            class: col(dir, "feature/class.u16")?,
            tiebreak: col(dir, "feature/tiebreak.u64")?,
            area_m2: col(dir, "feature/area_m2.f64")?,
            length_m: col(dir, "feature/length_m.f64")?,
            first_part: col(dir, "feature/first_part.u64")?,
            part_count: col(dir, "feature/part_count.u32")?,
            first_range: line_col(dir, "feature/first_range.u64", kind)?,
            range_count: line_col(dir, "feature/range_count.u32", kind)?,
            attrs: AttrTable::open(&dir.join("feature/attr"), &feature_fields)?,
            part_keep: match keep {
                Some(path) => Column::open(path)?,
                None => col(dir, "part/keep.i16")?,
            },
            part_role: col(dir, "part/role.u8")?,
            part_polygon: col(dir, "part/polygon.u32")?,
            part_size: col(dir, "part/size.f64")?,
            range_start: line_col(dir, "range/start.u32", kind)?,
            range_tuple: line_col(dir, "range/tuple.u32", kind)?,
            tuples: AttrTable::open(&dir.join("tuple/attr"), &tuple_fields)?,
        })
    }

    pub(crate) fn part(&self, row: usize, i: u32) -> PartRow {
        let p = self.first_part.as_slice()[row] as usize + i as usize;
        PartRow {
            keep: KeepZoom(self.part_keep.as_slice()[p]),
            role: PartRole::from_code(self.part_role.as_slice()[p]),
            polygon: self.part_polygon.as_slice()[p],
            size: self.part_size.as_slice()[p],
        }
    }

    pub(crate) fn range(&self, row: usize, i: u32) -> RangeRow {
        let r = self.first_range.as_slice()[row] as usize + i as usize;
        RangeRow {
            start: self.range_start.as_slice()[r],
            tuple: self.range_tuple.as_slice()[r],
        }
    }

    pub(crate) fn range_count(&self, row: usize) -> u32 {
        self.range_count.as_slice().get(row).copied().unwrap_or(0)
    }
}

pub(crate) struct DsTables {
    pub(crate) code: u8,
    pub(crate) kind: GeomKind,
    pub(crate) cells: CellTables,
    pub(crate) rows: RowTables,
}

pub struct Store {
    manifest: Manifest,
    pub(crate) index: Index,
    tree_level: Column<u8>,
    tree_hilbert: Column<u64>,
    tree_hash: Column<u128>,
    pub(crate) by_code: Vec<DatasetId>,
    pub(crate) ds: BTreeMap<DatasetId, DsTables>,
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
        Store::load(dir, dir, None, manifest::read(dir)?)
    }

    // Cell tables, index and tree under `cells`; feature rows under `rows`; part keeps under `keep` when given.
    pub(crate) fn load(
        cells: &Path,
        rows: &Path,
        keep: Option<&Path>,
        manifest: Manifest,
    ) -> Result<Store> {
        if manifest.format != FORMAT {
            return Err(format_err(
                &cells.join("manifest.toml"),
                format!("unsupported store format {}", manifest.format),
            ));
        }
        let mut by_code: Vec<(u8, DatasetId)> = manifest
            .datasets
            .iter()
            .map(|(id, d)| (d.index, *id))
            .collect();
        by_code.sort();
        if by_code
            .iter()
            .enumerate()
            .any(|(i, (code, _))| usize::from(*code) != i)
        {
            return Err(format_err(cells, "dataset codes are not 0..n"));
        }
        let mut ds = BTreeMap::new();
        for (id, d) in &manifest.datasets {
            let name = id.to_string();
            let keep_path = keep.map(|k| k.join(&name).join("part/keep.i16"));
            ds.insert(
                *id,
                DsTables {
                    code: d.index,
                    kind: id.kind,
                    cells: CellTables::open(&cells.join(&name), id.kind)?,
                    rows: RowTables::open(&rows.join(&name), keep_path.as_deref(), id.kind, d)?,
                },
            );
        }
        let tree = cells.join("tree");
        let store = Store {
            index: Index::open(cells)?,
            tree_level: Column::open_or_absent(&tree.join("level.u8"))?,
            tree_hilbert: Column::open_or_absent(&tree.join("hilbert.u64"))?,
            tree_hash: Column::open_or_absent(&tree.join("hash.u128"))?,
            by_code: by_code.into_iter().map(|(_, id)| id).collect(),
            ds,
            manifest,
        };
        let n = store.tree_level.len();
        if store.tree_hilbert.len() != n || store.tree_hash.len() != n {
            return Err(format_err(&tree, "tree columns differ in length"));
        }
        Ok(store)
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
        let t = &self.ds[&cells.ds];
        let ix = &self.index;
        let (lo, hi) = self.cell_rows(cells);
        let (ox, oy) = (frame.x >> GRID_SHIFT, frame.y >> GRID_SHIFT);
        let c = &t.cells;
        for i in lo..hi {
            if ix.dataset.as_slice()[i] != t.code {
                continue;
            }
            let node = ix.node(i);
            let (p0, pn) = (
                ix.piece_start.as_slice()[i] as usize,
                ix.piece_count.as_slice()[i] as usize,
            );
            let (j0, jn) = (
                ix.interior_start.as_slice()[i] as usize,
                ix.interior_count.as_slice()[i] as usize,
            );
            let starts = &c.piece_vertex_start.as_slice()[p0..p0 + pn];
            let v0 = starts.first().map_or(0, |&v| v as usize);
            let vn = ix.vertex_count.as_slice()[i] as usize;
            let xy_base = out.xy.len();
            let piece_base = out.pieces.len();
            let interior_base = out.interiors.len();

            out.pieces.extend((0..pn).map(|k| {
                let p = p0 + k;
                let end = starts.get(k + 1).map_or(v0 + vn, |&v| v as usize);
                Piece {
                    feature: FeatureRef(c.piece_feature.as_slice()[p]),
                    part: c.piece_part.as_slice()[p],
                    class: ClassCode(c.piece_class.as_slice()[p]),
                    offset: c.piece_offset.as_slice()[p],
                    left: c.piece_left.as_slice()[p],
                    right: c.piece_right.as_slice()[p],
                    xy: (xy_base + starts[k] as usize - v0) as u32..(xy_base + end - v0) as u32,
                }
            }));
            let xs = &c.vertex_x.as_slice()[v0..v0 + vn];
            let ys = &c.vertex_y.as_slice()[v0..v0 + vn];
            out.xy.extend(xs.iter().zip(ys).map(|(&x, &y)| GridXY {
                x: (i64::from(x) - ox) as i32,
                y: (i64::from(y) - oy) as i32,
            }));
            out.keep.extend(
                c.vertex_keep.as_slice()[v0..v0 + vn]
                    .iter()
                    .map(|&k| KeepZoom(k)),
            );
            if let Some(index) = c.vertex_index.as_slice().get(v0..v0 + vn) {
                out.index.extend_from_slice(index);
            }
            out.interiors.extend((j0..j0 + jn).map(|j| Interior {
                node,
                feature: FeatureRef(c.interior_feature.as_slice()[j]),
                part: c.interior_part.as_slice()[j],
            }));
            out.cells.push(CellInfo {
                node,
                ds: cells.ds,
                hash: ix.hash.as_slice()[i],
                pieces: piece_base as u32..(piece_base + pn) as u32,
                interiors: interior_base as u32..(interior_base + jn) as u32,
            });
        }
    }

    fn cell_rows(&self, cells: &CellRange) -> (usize, usize) {
        (
            self.index
                .lower_bound(cells.read_level, cells.level, cells.h.start),
            self.index
                .lower_bound(cells.read_level, cells.level, cells.h.end),
        )
    }

    // Index rows of the non-empty cells, in Hilbert order; for planning and keys without reading pieces.
    pub fn cells(&self, cells: &CellRange) -> impl Iterator<Item = CellEntry> + '_ {
        let code = self.ds[&cells.ds].code;
        let ix = &self.index;
        let (lo, hi) = self.cell_rows(cells);
        (lo..hi)
            .filter(move |&i| ix.dataset.as_slice()[i] == code)
            .map(move |i| CellEntry {
                node: ix.node(i),
                hash: ix.hash.as_slice()[i],
                pieces: ix.piece_count.as_slice()[i],
                interiors: ix.interior_count.as_slice()[i],
                vertices: ix.vertex_count.as_slice()[i],
            })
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
        let (levels, hilbert) = (self.tree_level.as_slice(), self.tree_hilbert.as_slice());
        let key = (n.z, n.hilbert());
        let i = first_not(levels.len(), |i| (levels[i], hilbert[i]) < key);
        (i < levels.len() && (levels[i], hilbert[i]) == key).then(|| self.tree_hash.as_slice()[i])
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
    fn rows(&self) -> &'a RowTables {
        &self.store.ds[&self.ds].rows
    }

    fn row(&self) -> usize {
        self.row as usize
    }

    pub fn id(&self) -> GersId {
        GersId(self.rows().id.as_slice()[self.row()])
    }

    pub fn class(&self) -> ClassCode {
        ClassCode(self.rows().class.as_slice()[self.row()])
    }

    pub fn tiebreak(&self) -> u64 {
        self.rows().tiebreak.as_slice()[self.row()]
    }

    pub fn area_m2(&self) -> f64 {
        self.rows().area_m2.as_slice()[self.row()]
    }

    pub fn length_m(&self) -> f64 {
        self.rows().length_m.as_slice()[self.row()]
    }

    pub fn part_count(&self) -> u32 {
        self.rows().part_count.as_slice()[self.row()]
    }

    pub fn part(&self, i: u32) -> PartRow {
        self.rows().part(self.row(), i)
    }

    // Zero for datasets that are not lines.
    pub fn range_count(&self) -> u32 {
        self.rows().range_count(self.row())
    }

    pub fn range(&self, i: u32) -> RangeRow {
        self.rows().range(self.row(), i)
    }

    // A tuple of this feature's dataset, as named by RangeRow::tuple.
    pub fn tuple(&self, t: u32) -> TupleView<'a> {
        self.store.tuple(self.ds, t)
    }

    // Points and polygons only (lines keep attributes in tuples). None when null; panics on an unlisted path.
    pub fn attr(&self, path: &str) -> Option<Value<'a>> {
        self.rows().attrs.get(path, self.row())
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
        self.store.ds[&self.ds]
            .rows
            .tuples
            .get(path, self.row as usize)
    }
}
