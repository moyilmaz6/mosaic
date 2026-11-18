use std::collections::BTreeMap;
use std::ops::Range;
use std::path::{Path, PathBuf};

use kiln_core::report::Run;
use kiln_core::{
    BASE_LEVEL, ClassCode, DatasetId, FeatureRef, GRID_SHIFT, GeomKind, GersId, KeepZoom, Node,
    WorldXY,
};
use kiln_settings::Limits;
use memmap2::MmapMut;
use rayon::prelude::*;

use crate::attrs::AttrWriter;
use crate::columns::{ColId, Sink, io_err, open_mut};
use crate::manifest::{self, DatasetManifest, FORMAT};
use crate::reader::attr_fields;
use crate::{AttrValue, Manifest, ManifestBase, PartRow, RangeRow, Result, Store, StoreError};

struct IndexCols {
    read_level: ColId,
    level: ColId,
    hilbert: ColId,
    dataset: ColId,
    piece_start: ColId,
    piece_count: ColId,
    interior_start: ColId,
    interior_count: ColId,
    vertex_count: ColId,
}

struct IndexRow {
    read_level: u8,
    level: u8,
    hilbert: u64,
    dataset: u8,
    piece_start: u64,
    piece_count: u32,
    interior_start: u64,
    interior_count: u32,
    vertex_count: u64,
}

impl IndexCols {
    fn open(sink: &mut Sink, root: &Path) -> Result<IndexCols> {
        let dir = root.join("index");
        let mut open = |name: &str| sink.open(dir.join(name));
        Ok(IndexCols {
            read_level: open("read_level.u8")?,
            level: open("level.u8")?,
            hilbert: open("hilbert.u64")?,
            dataset: open("dataset.u8")?,
            piece_start: open("piece_start.u64")?,
            piece_count: open("piece_count.u32")?,
            interior_start: open("interior_start.u64")?,
            interior_count: open("interior_count.u32")?,
            vertex_count: open("vertex_count.u64")?,
        })
    }

    fn put(&self, sink: &mut Sink, row: &IndexRow) {
        sink.put(self.read_level, row.read_level);
        sink.put(self.level, row.level);
        sink.put(self.hilbert, row.hilbert);
        sink.put(self.dataset, row.dataset);
        sink.put(self.piece_start, row.piece_start);
        sink.put(self.piece_count, row.piece_count);
        sink.put(self.interior_start, row.interior_start);
        sink.put(self.interior_count, row.interior_count);
        sink.put(self.vertex_count, row.vertex_count);
    }
}

struct CellCols {
    piece_feature: ColId,
    piece_part: ColId,
    piece_class: ColId,
    piece_offset: ColId,
    piece_left: ColId,
    piece_right: ColId,
    piece_vertex_start: ColId,
    vertex_x: ColId,
    vertex_y: ColId,
    vertex_keep: ColId,
    vertex_index: Option<ColId>,
    interior_feature: ColId,
    interior_part: ColId,
    pieces: u64,
    vertices: u64,
    interiors: u64,
}

impl CellCols {
    fn open(sink: &mut Sink, dir: &Path, kind: GeomKind) -> Result<CellCols> {
        let mut open = |name: &str| sink.open(dir.join(name));
        Ok(CellCols {
            piece_feature: open("piece/feature.u64")?,
            piece_part: open("piece/part.u32")?,
            piece_class: open("piece/class.u16")?,
            piece_offset: open("piece/offset.u32")?,
            piece_left: open("piece/left.u16")?,
            piece_right: open("piece/right.u16")?,
            piece_vertex_start: open("piece/vertex_start.u64")?,
            vertex_x: open("vertex/x.u32")?,
            vertex_y: open("vertex/y.u32")?,
            vertex_keep: open("vertex/keep.i16")?,
            vertex_index: (kind == GeomKind::Line)
                .then(|| open("vertex/index.u32"))
                .transpose()?,
            interior_feature: open("interior/feature.u64")?,
            interior_part: open("interior/part.u32")?,
            pieces: 0,
            vertices: 0,
            interiors: 0,
        })
    }
}

struct LineCols {
    first_range: ColId,
    range_count: ColId,
    range_start: ColId,
    range_tuple: ColId,
    ranges: u64,
}

struct RowCols {
    id: ColId,
    class: ColId,
    tiebreak: ColId,
    area_m2: ColId,
    length_m: ColId,
    first_part: ColId,
    part_count: ColId,
    part_keep: ColId,
    part_role: ColId,
    part_polygon: ColId,
    part_size: ColId,
    lines: Option<LineCols>,
    attrs: AttrWriter,
    tuples: AttrWriter,
    features: u64,
    parts: u64,
    tuple_rows: u32,
}

impl RowCols {
    fn open(sink: &mut Sink, dir: &Path, kind: GeomKind, d: &DatasetManifest) -> Result<RowCols> {
        let (feature_fields, tuple_fields) = attr_fields(d, kind);
        let mut open = |name: &str| sink.open(dir.join(name));
        let id = open("feature/id.u128")?;
        let class = open("feature/class.u16")?;
        let tiebreak = open("feature/tiebreak.u64")?;
        let area_m2 = open("feature/area_m2.f64")?;
        let length_m = open("feature/length_m.f64")?;
        let first_part = open("feature/first_part.u64")?;
        let part_count = open("feature/part_count.u32")?;
        let part_keep = open("part/keep.i16")?;
        let part_role = open("part/role.u8")?;
        let part_polygon = open("part/polygon.u32")?;
        let part_size = open("part/size.f64")?;
        let lines = if kind == GeomKind::Line {
            Some(LineCols {
                first_range: open("feature/first_range.u64")?,
                range_count: open("feature/range_count.u32")?,
                range_start: open("range/start.u32")?,
                range_tuple: open("range/tuple.u32")?,
                ranges: 0,
            })
        } else {
            None
        };
        Ok(RowCols {
            id,
            class,
            tiebreak,
            area_m2,
            length_m,
            first_part,
            part_count,
            part_keep,
            part_role,
            part_polygon,
            part_size,
            lines,
            attrs: AttrWriter::open(sink, &dir.join("feature/attr"), &feature_fields)?,
            tuples: AttrWriter::open(sink, &dir.join("tuple/attr"), &tuple_fields)?,
            features: 0,
            parts: 0,
            tuple_rows: 0,
        })
    }
}

struct DsWriter {
    code: u8,
    cells: CellCols,
    rows: Option<RowCols>,
}

// Derive mode: the old store being read, and a private copy of each part-keep column.
struct Levels {
    old: Store,
    keeps: BTreeMap<DatasetId, Option<MmapMut>>,
}

// Takes world-grid positions and logical rows; I/O errors surface at `finish`.
pub struct StoreWriter {
    dir: PathBuf,
    root: PathBuf,
    sink: Sink,
    manifest: Manifest,
    index: IndexCols,
    ds: BTreeMap<DatasetId, DsWriter>,
    levels: Option<Levels>,
    last_key: Option<(u8, u8, u64, u8)>,
    scratch_x: Vec<u32>,
    scratch_y: Vec<u32>,
    scratch_keep: Vec<i16>,
}

impl StoreWriter {
    // Merge: a new store. Entries of `dir` starting with '.' are not the store's and are left alone.
    pub fn create(dir: &Path, base: ManifestBase) -> Result<StoreWriter> {
        clear_store(dir)?;
        let datasets = base
            .datasets
            .into_iter()
            .zip(0u8..)
            .map(|((id, d), index)| {
                let manifest = DatasetManifest {
                    index,
                    features: 0,
                    classes: d.classes,
                    attributes: d.attributes,
                    range_attributes: d.range_attributes,
                    absent: d.absent,
                };
                (id, manifest)
            })
            .collect();
        let manifest = Manifest {
            format: FORMAT,
            engine_build: [0; 32],
            release: base.release,
            extent: base.extent,
            base_level: BASE_LEVEL,
            low_levels: base.low_levels,
            merkle_root: 0,
            cut_of: base.cut_of,
            limits: base.limits,
            sources: base.sources,
            datasets,
        };
        StoreWriter::start(dir, dir.to_owned(), manifest, None)
    }

    // Derive: replaces every row of read levels 0..P, every part keep, low_levels and limits.
    pub fn levels(dir: &Path, low_levels: u8, limits: Limits) -> Result<StoreWriter> {
        let old = Store::open(dir)?;
        let root = dir.join(".levels");
        match std::fs::remove_dir_all(&root) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(io_err(&root)(e)),
            _ => {}
        }
        let mut manifest = old.manifest().clone();
        manifest.low_levels = low_levels;
        manifest.limits = limits;
        let mut keeps = BTreeMap::new();
        for id in manifest.datasets.keys() {
            let name = id.to_string();
            let from = dir.join(&name).join("part/keep.i16");
            let to = root.join(&name).join("part/keep.i16");
            let parent = to.parent().expect("keep column has a directory");
            std::fs::create_dir_all(parent).map_err(io_err(parent))?;
            std::fs::copy(&from, &to).map_err(io_err(&from))?;
            keeps.insert(*id, open_mut(&to)?);
        }
        StoreWriter::start(dir, root, manifest, Some(Levels { old, keeps }))
    }

    fn start(
        dir: &Path,
        root: PathBuf,
        manifest: Manifest,
        levels: Option<Levels>,
    ) -> Result<StoreWriter> {
        std::fs::create_dir_all(&root).map_err(io_err(&root))?;
        let mut sink = Sink::default();
        let index = IndexCols::open(&mut sink, &root)?;
        let mut ds = BTreeMap::new();
        for (id, d) in &manifest.datasets {
            let ds_dir = root.join(id.to_string());
            let rows = if levels.is_none() {
                Some(RowCols::open(&mut sink, &ds_dir, id.kind, d)?)
            } else {
                None
            };
            ds.insert(
                *id,
                DsWriter {
                    code: d.index,
                    cells: CellCols::open(&mut sink, &ds_dir, id.kind)?,
                    rows,
                },
            );
        }
        Ok(StoreWriter {
            dir: dir.to_owned(),
            root,
            sink,
            manifest,
            index,
            ds,
            levels,
            last_key: None,
            scratch_x: Vec::new(),
            scratch_y: Vec::new(),
            scratch_keep: Vec::new(),
        })
    }

    fn rows(&mut self, ds: DatasetId) -> (&mut Sink, &mut RowCols) {
        let w = self.ds.get_mut(&ds).expect("dataset is not in the store");
        let rows = w
            .rows
            .as_mut()
            .expect("feature rows are written by `create` only");
        (&mut self.sink, rows)
    }

    // Rows in (tiebreak, id) order per dataset.
    pub fn feature(&mut self, ds: DatasetId, row: &FeatureIn) -> FeatureRef {
        let (sink, r) = self.rows(ds);
        sink.put(r.id, row.id.0);
        sink.put(r.class, row.class.0);
        sink.put(r.tiebreak, row.tiebreak);
        sink.put(r.area_m2, row.area_m2);
        sink.put(r.length_m, row.length_m);
        sink.put(r.first_part, r.parts);
        sink.put(r.part_count, row.parts.len() as u32);
        for p in &row.parts {
            sink.put(r.part_keep, p.keep.0);
            sink.put(r.part_role, p.role as u8);
            sink.put(r.part_polygon, p.polygon);
            sink.put(r.part_size, p.size);
        }
        r.parts += row.parts.len() as u64;
        match &mut r.lines {
            Some(lines) => {
                assert!(
                    row.attrs.is_empty(),
                    "line features keep attributes in tuples"
                );
                sink.put(lines.first_range, lines.ranges);
                sink.put(lines.range_count, row.ranges.len() as u32);
                for range in &row.ranges {
                    sink.put(lines.range_start, range.start);
                    sink.put(lines.range_tuple, range.tuple);
                }
                lines.ranges += row.ranges.len() as u64;
            }
            None => {
                assert!(row.ranges.is_empty(), "ranges belong to line datasets");
                r.attrs.push(sink, &row.attrs);
            }
        }
        r.features += 1;
        FeatureRef(r.features - 1)
    }

    pub fn tuple(&mut self, ds: DatasetId, row: &TupleIn) -> u32 {
        let (sink, r) = self.rows(ds);
        r.tuples.push(sink, &row.values);
        r.tuple_rows += 1;
        r.tuple_rows - 1
    }

    // Derive only: `create` takes each part's keep with its feature.
    pub fn part_keep(&mut self, ds: DatasetId, f: FeatureRef, part: u32, keep: KeepZoom) {
        let levels = self
            .levels
            .as_mut()
            .expect("part_keep needs a `levels` writer");
        let first = levels.old.ds[&ds].rows.first_part.as_slice()[f.0 as usize];
        let map = levels.keeps.get_mut(&ds).and_then(Option::as_mut);
        let keeps: &mut [i16] = bytemuck::cast_slice_mut(map.expect("dataset has no parts"));
        keeps[first as usize + part as usize] = keep.0;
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
        assert!(
            self.levels.is_none() || key.read_level != BASE_LEVEL,
            "derive leaves read level {BASE_LEVEL} untouched"
        );
        if pieces.is_empty() && interiors.is_empty() {
            return;
        }
        let w = self
            .ds
            .get_mut(&key.ds)
            .expect("dataset is not in the store");
        let order = (key.read_level, key.node.z, key.node.hilbert(), w.code);
        debug_assert!(self.last_key < Some(order), "cells out of order");
        self.last_key = Some(order);
        assert_eq!(keep.len(), xy.len(), "keep is index-parallel with xy");

        let (sink, c) = (&mut self.sink, &mut w.cells);
        self.index.put(
            sink,
            &IndexRow {
                read_level: key.read_level,
                level: key.node.z,
                hilbert: order.2,
                dataset: w.code,
                piece_start: c.pieces,
                piece_count: pieces.len() as u32,
                interior_start: c.interiors,
                interior_count: interiors.len() as u32,
                vertex_count: xy.len() as u64,
            },
        );
        for p in pieces {
            sink.put(c.piece_feature, p.feature.0);
            sink.put(c.piece_part, p.part);
            sink.put(c.piece_class, p.class.0);
            sink.put(c.piece_offset, p.offset);
            sink.put(c.piece_left, p.left);
            sink.put(c.piece_right, p.right);
            sink.put(c.piece_vertex_start, c.vertices + u64::from(p.xy.start));
        }
        self.scratch_x.clear();
        self.scratch_x
            .extend(xy.iter().map(|p| (p.x >> GRID_SHIFT) as u32));
        sink.put_slice(c.vertex_x, &self.scratch_x);
        self.scratch_y.clear();
        self.scratch_y.extend(xy.iter().map(|p| p.y >> GRID_SHIFT));
        sink.put_slice(c.vertex_y, &self.scratch_y);
        self.scratch_keep.clear();
        self.scratch_keep.extend(keep.iter().map(|k| k.0));
        sink.put_slice(c.vertex_keep, &self.scratch_keep);
        match c.vertex_index {
            Some(col) => {
                assert_eq!(index.len(), xy.len(), "index is index-parallel with xy");
                sink.put_slice(col, index);
            }
            None => assert!(index.is_empty(), "index is for line datasets"),
        }
        for i in interiors {
            sink.put(c.interior_feature, i.feature.0);
            sink.put(c.interior_part, i.part);
        }
        c.pieces += pieces.len() as u64;
        c.vertices += xy.len() as u64;
        c.interiors += interiors.len() as u64;
    }

    // Appends the old store's base cells after the new low levels, renumbering their rows.
    fn copy_base(&mut self) {
        let Some(levels) = &self.levels else { return };
        let old = &levels.old;
        let oi = &old.index;
        let b0 = oi
            .read_level
            .as_slice()
            .partition_point(|&r| r < BASE_LEVEL);
        let mut first: Vec<Option<(usize, usize)>> = vec![None; self.ds.len()];
        for i in b0..oi.len() {
            first[usize::from(oi.dataset.as_slice()[i])].get_or_insert((
                oi.piece_start.as_slice()[i] as usize,
                oi.interior_start.as_slice()[i] as usize,
            ));
        }
        let mut shifts = vec![(0u64, 0u64); first.len()];
        for (id, w) in &mut self.ds {
            let Some((a_p, a_j)) = first[usize::from(w.code)] else {
                continue;
            };
            let (o, sink, c) = (&old.ds[id].cells, &mut self.sink, &mut w.cells);
            let a_v = o
                .piece_vertex_start
                .as_slice()
                .get(a_p)
                .map_or(o.vertex_x.len(), |&v| v as usize);
            shifts[usize::from(w.code)] = (
                c.pieces.wrapping_sub(a_p as u64),
                c.interiors.wrapping_sub(a_j as u64),
            );
            let v_shift = c.vertices.wrapping_sub(a_v as u64);

            sink.put_slice(c.piece_feature, &o.piece_feature.as_slice()[a_p..]);
            sink.put_slice(c.piece_part, &o.piece_part.as_slice()[a_p..]);
            sink.put_slice(c.piece_class, &o.piece_class.as_slice()[a_p..]);
            sink.put_slice(c.piece_offset, &o.piece_offset.as_slice()[a_p..]);
            sink.put_slice(c.piece_left, &o.piece_left.as_slice()[a_p..]);
            sink.put_slice(c.piece_right, &o.piece_right.as_slice()[a_p..]);
            let starts: Vec<u64> = o.piece_vertex_start.as_slice()[a_p..]
                .iter()
                .map(|v| v.wrapping_add(v_shift))
                .collect();
            sink.put_slice(c.piece_vertex_start, &starts);
            sink.put_slice(c.vertex_x, &o.vertex_x.as_slice()[a_v..]);
            sink.put_slice(c.vertex_y, &o.vertex_y.as_slice()[a_v..]);
            sink.put_slice(c.vertex_keep, &o.vertex_keep.as_slice()[a_v..]);
            if let Some(col) = c.vertex_index {
                sink.put_slice(col, &o.vertex_index.as_slice()[a_v..]);
            }
            sink.put_slice(c.interior_feature, &o.interior_feature.as_slice()[a_j..]);
            sink.put_slice(c.interior_part, &o.interior_part.as_slice()[a_j..]);
            c.pieces += (o.piece_feature.len() - a_p) as u64;
            c.vertices += (o.vertex_x.len() - a_v) as u64;
            c.interiors += (o.interior_feature.len() - a_j) as u64;
        }
        for i in b0..oi.len() {
            let code = oi.dataset.as_slice()[i];
            let (p_shift, j_shift) = shifts[usize::from(code)];
            self.index.put(
                &mut self.sink,
                &IndexRow {
                    read_level: oi.read_level.as_slice()[i],
                    level: oi.level.as_slice()[i],
                    hilbert: oi.hilbert.as_slice()[i],
                    dataset: code,
                    piece_start: oi.piece_start.as_slice()[i].wrapping_add(p_shift),
                    piece_count: oi.piece_count.as_slice()[i],
                    interior_start: oi.interior_start.as_slice()[i].wrapping_add(j_shift),
                    interior_count: oi.interior_count.as_slice()[i],
                    vertex_count: oi.vertex_count.as_slice()[i],
                },
            );
        }
    }

    // Content hashes, tree and manifest (engine_build = run.build()); returns the Merkle root.
    pub fn finish(mut self, run: &mut Run) -> Result<u128> {
        self.copy_base();
        for w in self.ds.values_mut() {
            if let Some(r) = &mut w.rows {
                r.attrs.flush(&mut self.sink);
                r.tuples.flush(&mut self.sink);
            }
        }
        self.sink.finish()?;
        if let Some(levels) = &self.levels {
            for map in levels.keeps.values().flatten() {
                map.flush().map_err(io_err(&self.root))?;
            }
        }
        for (id, w) in &self.ds {
            if let Some(r) = &w.rows
                && let Some(d) = self.manifest.datasets.get_mut(id)
            {
                d.features = r.features;
            }
        }

        let (hashes, tree) = {
            let keep_root = self.levels.as_ref().map(|_| self.root.as_path());
            let store = Store::load(&self.root, &self.dir, keep_root, self.manifest.clone())?;
            let hashes: Vec<u128> = (0..store.index.len())
                .into_par_iter()
                .map(|i| store.cell_hash(i))
                .collect();
            let tree = store.build_tree(&hashes);
            (hashes, tree)
        };
        self.manifest.merkle_root = tree[0].first().map_or(0, |&(_, hash)| hash);
        self.manifest.engine_build = run.build();
        write_file(
            &self.root.join("index/hash.u128"),
            bytemuck::cast_slice(&hashes),
        )?;
        let nodes = || {
            tree.iter()
                .enumerate()
                .flat_map(|(z, l)| l.iter().map(move |&(h, v)| (z as u8, h, v)))
        };
        let levels: Vec<u8> = nodes().map(|n| n.0).collect();
        let hilbert: Vec<u64> = nodes().map(|n| n.1).collect();
        let node_hashes: Vec<u128> = nodes().map(|n| n.2).collect();
        write_file(&self.root.join("tree/level.u8"), &levels)?;
        write_file(
            &self.root.join("tree/hilbert.u64"),
            bytemuck::cast_slice(&hilbert),
        )?;
        write_file(
            &self.root.join("tree/hash.u128"),
            bytemuck::cast_slice(&node_hashes),
        )?;

        self.levels = None;
        if self.root != self.dir {
            move_tree(&self.root, &self.dir)?;
            std::fs::remove_dir_all(&self.root).map_err(io_err(&self.root))?;
        }
        manifest::write(&self.dir, &self.manifest)?;
        for id in self.manifest.datasets.keys() {
            let path = self.dir.join(id.to_string());
            run.add_disk(&path, dir_bytes(&path)?);
        }
        for name in ["index", "tree"] {
            let path = self.dir.join(name);
            run.add_disk(&path, dir_bytes(&path)?);
        }
        Ok(self.manifest.merkle_root)
    }
}

// The store owns every entry of its directory not starting with '.'; the rest (`.work`, `.levels`,
// a check's scratch) belong to whoever made them. An earlier store is replaced; any other content stops.
fn clear_store(dir: &Path) -> Result<()> {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(io_err(dir)(e)),
    };
    let mut owned = Vec::new();
    for entry in entries {
        let entry = entry.map_err(io_err(dir))?;
        if !entry.file_name().to_string_lossy().starts_with('.') {
            owned.push(entry.path());
        }
    }
    if owned.is_empty() {
        return Ok(());
    }
    if !dir.join(manifest::FILE).is_file() {
        return Err(StoreError::Format {
            path: dir.to_owned(),
            message: "not empty and not a store; refusing to write a store here".to_owned(),
        });
    }
    for path in owned {
        let removed = if path.is_dir() {
            std::fs::remove_dir_all(&path)
        } else {
            std::fs::remove_file(&path)
        };
        removed.map_err(io_err(&path))?;
    }
    Ok(())
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(io_err(parent))?;
    }
    std::fs::write(path, bytes).map_err(io_err(path))
}

fn move_tree(src: &Path, dst: &Path) -> Result<()> {
    std::fs::create_dir_all(dst).map_err(io_err(dst))?;
    for entry in std::fs::read_dir(src).map_err(io_err(src))? {
        let entry = entry.map_err(io_err(src))?;
        let to = dst.join(entry.file_name());
        if entry.file_type().map_err(io_err(src))?.is_dir() {
            move_tree(&entry.path(), &to)?;
        } else {
            std::fs::rename(entry.path(), &to).map_err(io_err(&to))?;
        }
    }
    Ok(())
}

fn dir_bytes(dir: &Path) -> Result<u64> {
    let mut total = 0;
    for entry in std::fs::read_dir(dir).map_err(io_err(dir))? {
        let entry = entry.map_err(io_err(dir))?;
        let meta = entry.metadata().map_err(io_err(dir))?;
        total += if meta.is_dir() {
            dir_bytes(&entry.path())?
        } else {
            meta.len()
        };
    }
    Ok(total)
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
