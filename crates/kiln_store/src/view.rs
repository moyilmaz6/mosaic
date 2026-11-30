#![allow(unsafe_code)] // mapping the store files

use std::fs::File;
use std::ops::Range;
use std::path::Path;

use bytemuck::Pod;
use kiln_core::{DatasetId, KeepZoom, Pos};
use kiln_settings::AttrKind;
#[cfg(unix)]
use memmap2::Advice;
use memmap2::Mmap;

use crate::format::{
    CellRow, ClassEntry, ClassRun, FeatureRow, Header, InteriorRow, KEEP_MAGIC, PartRow, PieceRow,
    RANK_ROWS, RangeRow, SHARD_MAGIC, Section, VERSION, WideRow, tag,
};
use crate::manifest::{self, DatasetManifest, Manifest, ShardEntry};
use crate::{Result, StoreError, io_err};

// An open store: the manifest and every shard and keep file mapped, which must not change while it is open.
pub struct Store {
    manifest: Manifest,
    files: Vec<Vec<ShardFiles>>,
}

struct ShardFiles {
    base: Mmap,
    keep: Mmap,
    sections: Vec<Section>,
    keep_sections: Vec<Section>,
}

struct Mapped<'a> {
    sections: Vec<Section>,
    path: &'a Path,
}

impl Mapped<'_> {
    fn bad(&self, message: impl Into<String>) -> StoreError {
        StoreError::Format {
            path: self.path.to_owned(),
            message: message.into(),
        }
    }

    fn require(&self, tag: u32, len: u64) -> Result<()> {
        match self.sections.iter().find(|s| s.tag == tag) {
            Some(s) if s.len == len => Ok(()),
            Some(s) => Err(self.bad(format!("section {tag:#x}: {} bytes, not {len}", s.len))),
            None => Err(self.bad(format!("no section {tag:#x}"))),
        }
    }
}

fn map(path: &Path, magic: [u8; 8]) -> Result<(Mmap, Header, Vec<Section>)> {
    let file = File::open(path).map_err(io_err(path))?;
    // SAFETY: store files are written once and never modified while a store is open.
    // SAFETY: store files are written once and never modified while a store is open.
    // SAFETY: store files are written once and never modified while a store is open.
    // SAFETY: store files are written once and never modified while a store is open.
    let mmap = unsafe { Mmap::map(&file) }.map_err(io_err(path))?;
    let (header, table) = sections(&mmap, path, magic)?;
    Ok((mmap, header, table))
}

pub(crate) fn sections(
    bytes: &[u8],
    path: &Path,
    magic: [u8; 8],
) -> Result<(Header, Vec<Section>)> {
    let bad = |message: &str| StoreError::Format {
        path: path.to_owned(),
        message: message.to_owned(),
    };
    let header: Header = *bytemuck::try_from_bytes(
        bytes
            .get(..size_of::<Header>())
            .ok_or_else(|| bad("short header"))?,
    )
    .map_err(|_| bad("misaligned header"))?;
    if header.magic != magic || header.version != VERSION {
        return Err(bad("not a store file of this format"));
    }
    let end = size_of::<Header>() + header.sections as usize * size_of::<Section>();
    let table: &[Section] = bytemuck::try_cast_slice(
        bytes
            .get(size_of::<Header>()..end)
            .ok_or_else(|| bad("short section table"))?,
    )
    .map_err(|_| bad("misaligned section table"))?;
    for s in table {
        if s.offset % 8 != 0
            || s.offset
                .checked_add(s.len)
                .is_none_or(|e| e > bytes.len() as u64)
        {
            return Err(bad("a section lies outside the file"));
        }
    }
    Ok((header, table.to_vec()))
}

fn elem(kind: AttrKind, part: u32) -> u64 {
    match (part, kind.stored()) {
        (tag::VALID, _) => 8,
        (tag::RANK | tag::ITEMS, _) => 4,
        (tag::BYTES, _) => 1,
        (_, AttrKind::Bool | AttrKind::Int | AttrKind::Float) => 8,
        _ => 4,
    }
}

impl Store {
    pub fn open(dir: &Path) -> Result<Store> {
        let manifest = manifest::read(dir)?;
        let files = manifest
            .datasets
            .iter()
            .map(|(&ds, d)| {
                d.shards
                    .iter()
                    .map(|e| open_shard(dir, ds, d, e))
                    .collect::<Result<Vec<_>>>()
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(Store { manifest, files })
    }

    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    // Resolved once per rule: a view over every shard of the dataset.
    pub fn dataset(&self, ds: DatasetId) -> Option<DatasetView<'_>> {
        let (i, (_, manifest)) = self
            .manifest
            .datasets
            .iter()
            .enumerate()
            .find(|(_, (id, _))| **id == ds)?;
        let shards = manifest
            .shards
            .iter()
            .zip(&self.files[i])
            .map(|(entry, f)| ShardView::new(entry, f))
            .collect();
        Some(DatasetView { manifest, shards })
    }
}

fn open_shard(
    dir: &Path,
    ds: DatasetId,
    d: &DatasetManifest,
    e: &ShardEntry,
) -> Result<ShardFiles> {
    let path = manifest::shard_path(dir, ds, &e.name);
    let (base, header, sections) = map(&path, SHARD_MAGIC)?;
    let m = Mapped {
        sections,
        path: &path,
    };
    let counts = [
        e.features,
        e.parts,
        e.pieces,
        e.cells,
        e.vertices,
        e.interiors,
        e.ranges,
        e.tuples,
    ];
    if header.counts != counts {
        return Err(m.bad("counts differ from the manifest"));
    }
    let size = |n: u64, t: usize| n * t as u64;
    m.require(tag::FEATURES, size(e.features + 1, size_of::<FeatureRow>()))?;
    m.require(tag::PARTS, size(e.parts, size_of::<PartRow>()))?;
    m.require(tag::PIECES, size(e.pieces, size_of::<PieceRow>()))?;
    m.require(tag::BBOX, size(e.pieces, 8))?;
    m.require(tag::CELL_KEYS, size(e.cells, 8))?;
    m.require(tag::CELLS, size(e.cells + 1, size_of::<CellRow>()))?;
    m.require(tag::XY, size(e.vertices, size_of::<Pos>()))?;
    m.require(tag::KEEP, size(e.vertices, 2))?;
    m.require(tag::INTERIOR_KEYS, size(e.interiors, 8))?;
    m.require(tag::INTERIORS, size(e.interiors, size_of::<InteriorRow>()))?;
    m.require(tag::WIDE, size(e.wide, size_of::<WideRow>()))?;
    let ranged = m.sections.iter().any(|s| s.tag == tag::FIRST_RANGE);
    if ranged || e.ranges > 0 {
        m.require(tag::FIRST_RANGE, size(e.features + 1, 4))?;
        m.require(tag::RANGES, size(e.ranges, size_of::<RangeRow>()))?;
        m.require(tag::ALONG, size(e.vertices, 4))?;
    } else if m.sections.iter().any(|s| s.tag == tag::ALONG) {
        return Err(m.bad("along outside a line dataset"));
    }
    for s in &m.sections {
        let field = |base: u32| {
            let a = (s.tag - base) / 8;
            d.attributes
                .get(a as usize)
                .map(|spec| elem(spec.kind, s.tag % 8))
                .ok_or_else(|| m.bad(format!("section {:#x}: no such attribute", s.tag)))
        };
        let len = match s.tag {
            tag::RUNS => size_of::<ClassRun>() as u64,
            tag::CLASSES => size_of::<ClassEntry>() as u64,
            tag::FIRST_RANGE | tag::ALONG => 4,
            tag::RANGES => size_of::<RangeRow>() as u64,
            tag::WIDE => size_of::<WideRow>() as u64,
            t if t >= tag::tuple(0, 0) => field(tag::tuple(0, 0))?,
            t if t >= tag::attr(0, 0) => field(tag::attr(0, 0))?,
            _ => 1,
        };
        if s.len % len != 0 {
            return Err(m.bad(format!("section {:#x} is not whole rows", s.tag)));
        }
    }
    let keep_path = manifest::keep_path(dir, ds, &e.name);
    let (keep, keep_header, keep_sections) = map(&keep_path, KEEP_MAGIC)?;
    let k = Mapped {
        sections: keep_sections,
        path: &keep_path,
    };
    if keep_header.counts[..2] != [e.parts, e.pieces] {
        return Err(k.bad("counts differ from the manifest"));
    }
    let blocks = keep_header.counts[2];
    m.require(tag::BLOCK_BBOX, blocks * 8)?;
    k.require(tag::PART_KEEP, e.parts * 2)?;
    k.require(tag::PIECE_KEEP, e.pieces * 2)?;
    k.require(tag::BLOCK_KEEP, blocks * 2)?;
    let order_ok =
        k.sections
            .iter()
            .map(|s| s.tag)
            .eq([tag::PART_KEEP, tag::PIECE_KEEP, tag::BLOCK_KEEP]);
    if !order_ok {
        return Err(k.bad("unexpected sections"));
    }
    Ok(ShardFiles {
        base,
        keep,
        sections: m.sections,
        keep_sections: k.sections,
    })
}

// A dataset's shards, each a complete feature set; at shard borders one cell has pieces in more than one shard.
pub struct DatasetView<'a> {
    pub manifest: &'a DatasetManifest,
    pub shards: Vec<ShardView<'a>>,
}

// An attribute resolved by path, for `ShardView::column`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attr {
    index: u32,
    kind: AttrKind,
}

impl DatasetView<'_> {
    pub fn attribute(&self, path: &str) -> Option<Attr> {
        let (i, spec) = (0u32..)
            .zip(&self.manifest.attributes)
            .find(|(_, a)| a.path == path)?;
        Some(Attr {
            index: i,
            kind: spec.kind,
        })
    }
}

// Borrowed slices of one mapped shard and its keeps; nothing is copied.
#[derive(Clone, Copy)]
pub struct ShardView<'a> {
    pub entry: &'a ShardEntry,
    features: &'a [FeatureRow],
    parts: &'a [PartRow],
    part_keep: &'a [KeepZoom],
    pieces: &'a [PieceRow],
    bbox: &'a [[i16; 4]],
    piece_keep: &'a [KeepZoom],
    cell_keys: &'a [u64],
    cells: &'a [CellRow],
    runs: &'a [ClassRun],
    blocks: &'a [[i16; 4]],
    block_keep: &'a [KeepZoom],
    xy: &'a [Pos],
    keep: &'a [KeepZoom],
    interior_keys: &'a [u64],
    interiors: &'a [InteriorRow],
    classes: &'a [ClassEntry],
    class_bytes: &'a [u8],
    wide: &'a [WideRow],
    first_range: &'a [u32],
    ranges: &'a [RangeRow],
    along: &'a [u32],
    base: &'a [u8],
    sections: &'a [Section],
    files: &'a ShardFiles,
}

// Pieces in (class, ordinary first, row, part, offset) order, their vertices, and its runs' block rows.
#[derive(Clone, Copy, Debug)]
pub struct CellView<'a> {
    pub hilbert: u64,
    pub runs: &'a [ClassRun],
    pub pieces: &'a [PieceRow],
    pub bbox: &'a [[i16; 4]],
    pub piece_keep: &'a [KeepZoom],
    pub blocks: &'a [[i16; 4]],
    pub block_keep: &'a [KeepZoom],
    pub xy: &'a [Pos],
    pub keep: &'a [KeepZoom],
    // A line dataset's along per vertex, parallel to `xy`; empty otherwise.
    pub along: &'a [u32],
}

impl CellView<'_> {
    // Piece i's range of `xy`, `keep` and `along`.
    #[inline]
    pub fn vertices(&self, i: usize) -> Range<usize> {
        let end = self
            .pieces
            .get(i + 1)
            .map_or(self.xy.len(), |p| p.vertex as usize);
        self.pieces[i].vertex as usize..end
    }
}

#[cfg(unix)]
fn advise<T>(map: &Mmap, items: &[T], r: Range<usize>) {
    if r.is_empty() {
        return;
    }
    let size = size_of::<T>();
    let offset = items.as_ptr().addr() - map.as_ptr().addr() + r.start * size;
    let _ = map.advise_range(Advice::WillNeed, offset, r.len() * size);
}

#[cfg(not(unix))]
fn advise<T>(_: &Mmap, _: &[T], _: Range<usize>) {}

fn section<'a, T: Pod>(bytes: &'a [u8], sections: &[Section], tag: u32) -> &'a [T] {
    sections.iter().find(|s| s.tag == tag).map_or(&[], |s| {
        bytemuck::cast_slice(&bytes[s.offset as usize..(s.offset + s.len) as usize])
    })
}

impl<'a> ShardView<'a> {
    fn new(entry: &'a ShardEntry, f: &'a ShardFiles) -> ShardView<'a> {
        let (b, s, ks) = (&f.base[..], &f.sections[..], &f.keep_sections[..]);
        ShardView {
            entry,
            features: section(b, s, tag::FEATURES),
            parts: section(b, s, tag::PARTS),
            part_keep: section(&f.keep, ks, tag::PART_KEEP),
            pieces: section(b, s, tag::PIECES),
            bbox: section(b, s, tag::BBOX),
            piece_keep: section(&f.keep, ks, tag::PIECE_KEEP),
            cell_keys: section(b, s, tag::CELL_KEYS),
            cells: section(b, s, tag::CELLS),
            runs: section(b, s, tag::RUNS),
            blocks: section(b, s, tag::BLOCK_BBOX),
            block_keep: section(&f.keep, ks, tag::BLOCK_KEEP),
            xy: section(b, s, tag::XY),
            keep: section(b, s, tag::KEEP),
            interior_keys: section(b, s, tag::INTERIOR_KEYS),
            interiors: section(b, s, tag::INTERIORS),
            classes: section(b, s, tag::CLASSES),
            class_bytes: section(b, s, tag::CLASS_BYTES),
            wide: section(b, s, tag::WIDE),
            first_range: section(b, s, tag::FIRST_RANGE),
            ranges: section(b, s, tag::RANGES),
            along: section(b, s, tag::ALONG),
            base: b,
            sections: s,
            files: f,
        }
    }

    // Indices of the cells in the z13 Hilbert range `h`, by two binary searches.
    pub fn cell_span(&self, h: Range<u64>) -> Range<usize> {
        let keys = self.cell_keys;
        if self.entry.overlaps(&h) {
            keys.partition_point(|&k| k < h.start)..keys.partition_point(|&k| k < h.end)
        } else {
            0..0
        }
    }

    // Cells in the z13 Hilbert range `h`.
    pub fn cells(&self, h: Range<u64>) -> impl Iterator<Item = CellView<'a>> + use<'a> {
        let view = *self;
        self.cell_span(h).map(move |i| view.cell(i))
    }

    // Asks the kernel to read ahead the rows and vertices of cells `span`.
    pub fn will_need(&self, span: Range<usize>) {
        if span.is_empty() {
            return;
        }
        let (c, next) = (self.cells[span.start], self.cells[span.end]);
        let pieces = c.piece as usize..next.piece as usize;
        let vertices = c.vertex as usize..next.vertex as usize;
        let blocks = c.block as usize..next.block as usize;
        let (base, keep) = (&self.files.base, &self.files.keep);
        advise(base, self.runs, c.run as usize..next.run as usize);
        advise(base, self.pieces, pieces.clone());
        advise(base, self.bbox, pieces.clone());
        advise(keep, self.piece_keep, pieces);
        advise(base, self.blocks, blocks.clone());
        advise(keep, self.block_keep, blocks);
        advise(base, self.xy, vertices.clone());
        advise(base, self.keep, vertices.clone());
        if !self.along.is_empty() {
            advise(base, self.along, vertices);
        }
    }

    // Every cell's z13 Hilbert index, ascending.
    pub fn cell_keys(&self) -> &'a [u64] {
        self.cell_keys
    }

    #[inline]
    pub fn cell(&self, i: usize) -> CellView<'a> {
        let (c, next) = (self.cells[i], self.cells[i + 1]);
        let pieces = c.piece as usize..next.piece as usize;
        let vertices = c.vertex as usize..next.vertex as usize;
        let blocks = c.block as usize..next.block as usize;
        CellView {
            hilbert: self.cell_keys[i],
            runs: &self.runs[c.run as usize..next.run as usize],
            pieces: &self.pieces[pieces.clone()],
            bbox: &self.bbox[pieces.clone()],
            piece_keep: &self.piece_keep[pieces],
            blocks: &self.blocks[blocks.clone()],
            block_keep: &self.block_keep[blocks],
            xy: &self.xy[vertices.clone()],
            keep: &self.keep[vertices.clone()],
            along: if self.along.is_empty() {
                &[]
            } else {
                &self.along[vertices]
            },
        }
    }

    // Rows without the closing row, in (tiebreak, id) order, which a head patched in place leaves.
    #[inline]
    pub fn features(&self) -> &'a [FeatureRow] {
        &self.features[..self.features.len() - 1]
    }

    #[inline]
    pub fn feature(&self, row: u32) -> &'a FeatureRow {
        &self.features[row as usize]
    }

    #[inline]
    fn part_range(&self, row: u32) -> Range<usize> {
        let r = row as usize;
        self.features[r].first_part as usize..self.features[r + 1].first_part as usize
    }

    #[inline]
    pub fn parts(&self, row: u32) -> &'a [PartRow] {
        &self.parts[self.part_range(row)]
    }

    #[inline]
    pub fn part_keep(&self, row: u32) -> &'a [KeepZoom] {
        &self.part_keep[self.part_range(row)]
    }

    // Interior nodes whose first z13 cell lies in `h`: keys (first hilbert << 8 | level) and rows.
    pub fn interiors(&self, h: Range<u64>) -> (&'a [u64], &'a [InteriorRow]) {
        let keys = self.interior_keys;
        let r =
            keys.partition_point(|&k| k >> 8 < h.start)..keys.partition_point(|&k| k >> 8 < h.end);
        (&keys[r.clone()], &self.interiors[r])
    }

    // The box of a feature's stored vertices [min x, min y, max x, max y], inclusive; None when every piece is LOCAL.
    #[inline]
    pub fn wide_box(&self, row: u32) -> Option<[u32; 4]> {
        let w = self.wide;
        w.binary_search_by_key(&row, |r| r.feature)
            .ok()
            .map(|i| [w[i].lo[0], w[i].lo[1], w[i].hi[0], w[i].hi[1]])
    }

    pub fn class_count(&self) -> usize {
        self.classes.len()
    }

    // (subtype, class) of a shard-local class code.
    pub fn class(&self, code: u16) -> [Option<&'a [u8]>; 2] {
        let e = self.classes[usize::from(code)];
        [e.subtype, e.class].map(|[start, len]| {
            (len != ClassEntry::NONE)
                .then(|| &self.class_bytes[start as usize..(start + len) as usize])
        })
    }

    // A feature attribute by feature row.
    pub fn column(&self, attr: Attr) -> Column<'a> {
        self.sparse_column(attr, tag::attr)
    }

    // A line dataset's tuple field by tuple row (`RangeRow::tuple`); the same handles as `column`.
    pub fn tuple_column(&self, attr: Attr) -> Column<'a> {
        self.sparse_column(attr, tag::tuple)
    }

    pub fn tuple_count(&self) -> usize {
        self.entry.tuples as usize
    }

    // A stroke's ranges in vertex order; empty outside line datasets.
    #[inline]
    pub fn ranges(&self, row: u32) -> &'a [RangeRow] {
        let r = row as usize;
        match self.first_range.get(r..r + 2) {
            Some(&[a, b]) => &self.ranges[a as usize..b as usize],
            _ => &[],
        }
    }

    fn sparse_column(&self, attr: Attr, tag_of: fn(u32, u32) -> u32) -> Column<'a> {
        fn part<'a, T: Pod>(v: &ShardView<'a>, tag: u32) -> &'a [T] {
            section(v.base, v.sections, tag)
        }
        let at = |p: u32| tag_of(attr.index, p);
        let valid = part(self, at(tag::VALID));
        if valid.is_empty() {
            return Column::Null;
        }
        let sparse = Sparse {
            valid,
            rank: part(self, at(tag::RANK)),
        };
        let strs = |p| Strs {
            offsets: part(self, at(p)),
            bytes: part(self, at(tag::BYTES)),
        };
        let lists = || Lists {
            lists: part(self, at(tag::VALUES)),
            items: strs(tag::ITEMS),
        };
        match attr.kind.stored() {
            AttrKind::Bool => Column::Bool(sparse, part(self, at(tag::VALUES))),
            AttrKind::Int => Column::Int(sparse, part(self, at(tag::VALUES))),
            AttrKind::Float => Column::Float(sparse, part(self, at(tag::VALUES))),
            AttrKind::String => Column::Str(sparse, strs(tag::VALUES)),
            AttrKind::StringMap => Column::Map(sparse, lists()),
            _ => Column::List(sparse, lists()),
        }
    }
}

// Valid bits and ranks: the value slot of a non-null row.
#[derive(Clone, Copy, Debug)]
pub struct Sparse<'a> {
    valid: &'a [u64],
    rank: &'a [u32],
}

impl Sparse<'_> {
    #[inline]
    pub fn slot(&self, row: u32) -> Option<usize> {
        let (w, bit) = ((row >> 6) as usize, row & 63);
        let word = self.valid[w];
        if word >> bit & 1 == 0 {
            return None;
        }
        let block = (row / RANK_ROWS) as usize;
        let before: u32 = self.valid[block * (RANK_ROWS as usize / 64)..w]
            .iter()
            .map(|v| v.count_ones())
            .sum();
        Some((self.rank[block] + before + (word & ((1 << bit) - 1)).count_ones()) as usize)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Strs<'a> {
    offsets: &'a [u32],
    bytes: &'a [u8],
}

impl<'a> Strs<'a> {
    #[inline]
    pub fn get(&self, k: usize) -> &'a [u8] {
        &self.bytes[self.offsets[k] as usize..self.offsets[k + 1] as usize]
    }
}

// A list's items; a map's items are its keys and values in turn.
#[derive(Clone, Copy, Debug)]
pub struct Lists<'a> {
    lists: &'a [u32],
    items: Strs<'a>,
}

impl<'a> Lists<'a> {
    #[inline]
    pub fn get(&self, k: usize) -> StrList<'a> {
        StrList {
            items: self.items,
            range: self.lists[k] as usize..self.lists[k + 1] as usize,
        }
    }
}

#[derive(Clone, Debug)]
pub struct StrList<'a> {
    items: Strs<'a>,
    range: Range<usize>,
}

impl<'a> Iterator for StrList<'a> {
    type Item = &'a [u8];

    #[inline]
    fn next(&mut self) -> Option<&'a [u8]> {
        self.range.next().map(|i| self.items.get(i))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        self.range.size_hint()
    }
}

impl ExactSizeIterator for StrList<'_> {}

#[derive(Clone, Copy, Debug)]
pub enum Column<'a> {
    Null,
    Bool(Sparse<'a>, &'a [u64]),
    Int(Sparse<'a>, &'a [i64]),
    Float(Sparse<'a>, &'a [f64]),
    Str(Sparse<'a>, Strs<'a>),
    List(Sparse<'a>, Lists<'a>),
    Map(Sparse<'a>, Lists<'a>),
}

#[derive(Clone, Debug)]
pub enum Value<'a> {
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(&'a [u8]),
    List(StrList<'a>),
    Map(StrList<'a>),
}

impl<'a> Column<'a> {
    #[inline]
    pub fn get(&self, row: u32) -> Option<Value<'a>> {
        Some(match self {
            Column::Null => return None,
            Column::Bool(s, bits) => {
                let k = s.slot(row)?;
                Value::Bool(bits[k >> 6] >> (k & 63) & 1 != 0)
            }
            Column::Int(s, v) => Value::Int(v[s.slot(row)?]),
            Column::Float(s, v) => Value::Float(v[s.slot(row)?]),
            Column::Str(s, v) => Value::Str(v.get(s.slot(row)?)),
            Column::List(s, v) => Value::List(v.get(s.slot(row)?)),
            Column::Map(s, v) => Value::Map(v.get(s.slot(row)?)),
        })
    }
}
