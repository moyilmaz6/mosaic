use std::fs::OpenOptions;
use std::path::{Path, PathBuf};

use bytemuck::Pod;
use kiln_core::{BASE_LEVEL, DatasetId, GRID_SHIFT, GRID_STEPS, KeepZoom, Node, Pos};

use crate::format::{
    CellRow, ClassEntry, ClassRun, FeatureRow, Header, InteriorRow, KEEP_MAGIC, PartRow, PieceRow,
    RANK_ROWS, RangeRow, SHARD_MAGIC, Section, VERSION, WideRow, tag,
};
use crate::manifest::{self, Manifest, ShardEntry};
use crate::{Result, StoreError, io_err, view};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Head {
    pub id: [u64; 2],
    pub tiebreak: u64,
    pub fact: f64,
}

// Element counts of a shard's sections; `features` excludes the closing row. Ranges, along and tuples (line datasets) are optional sections.
#[derive(Clone, Debug, Default)]
pub struct ShardSizes {
    pub features: usize,
    pub parts: usize,
    pub pieces: usize,
    pub cells: usize,
    pub runs: usize,
    pub blocks: usize,
    pub vertices: usize,
    pub interiors: usize,
    pub classes: usize,
    pub class_bytes: usize,
    pub wide: usize,
    pub ranges: usize,
    pub tuples: usize,
    pub attrs: Vec<AttrSize>,
    pub tuple_attrs: Vec<AttrSize>,
}

// values: non-null rows. A column with no value has no section. List items of a map are its keys and values.
#[derive(Clone, Copy, Debug)]
pub enum AttrSize {
    Bool {
        values: usize,
    },
    Int {
        values: usize,
    },
    Float {
        values: usize,
    },
    Str {
        values: usize,
        bytes: usize,
    },
    List {
        values: usize,
        items: usize,
        bytes: usize,
    },
}

impl AttrSize {
    fn values(self) -> usize {
        match self {
            AttrSize::Bool { values }
            | AttrSize::Int { values }
            | AttrSize::Float { values }
            | AttrSize::Str { values, .. }
            | AttrSize::List { values, .. } => values,
        }
    }
}

// One shard file in memory: header, section table and zeroed sections, filled through `ShardBuf::slices`.
pub struct ShardBuf {
    words: Vec<u64>,
    sections: Vec<Section>,
    ranges: bool,
    attrs: Vec<AttrSize>,
    tuple_attrs: Vec<AttrSize>,
}

pub struct ShardMut<'a> {
    // features + 1 rows.
    pub features: &'a mut [FeatureRow],
    pub parts: &'a mut [PartRow],
    pub pieces: &'a mut [PieceRow],
    pub bbox: &'a mut [[i16; 4]],
    pub cell_keys: &'a mut [u64],
    // cells + 1 rows.
    pub cells: &'a mut [CellRow],
    pub runs: &'a mut [ClassRun],
    pub blocks: &'a mut [[i16; 4]],
    pub xy: &'a mut [Pos],
    pub keep: &'a mut [KeepZoom],
    pub interior_keys: &'a mut [u64],
    pub interiors: &'a mut [InteriorRow],
    pub classes: &'a mut [ClassEntry],
    pub class_bytes: &'a mut [u8],
    pub wide: &'a mut [WideRow],
    // features + 1 rows, or none without ranges.
    pub first_range: &'a mut [u32],
    pub ranges: &'a mut [RangeRow],
    // Parallel to `xy`, or none without ranges.
    pub along: &'a mut [u32],
    pub attrs: Vec<AttrMut<'a>>,
    pub tuple_attrs: Vec<AttrMut<'a>>,
}

// valid: one bit per row; rank: non-null rows before each block of `RANK_ROWS` rows.
pub struct SparseMut<'a> {
    pub valid: &'a mut [u64],
    pub rank: &'a mut [u32],
}

// Str offsets and List lists/items hold values + 1 and items + 1 offsets.
pub enum AttrMut<'a> {
    Null,
    Bool(SparseMut<'a>, &'a mut [u64]),
    Int(SparseMut<'a>, &'a mut [i64]),
    Float(SparseMut<'a>, &'a mut [f64]),
    Str(SparseMut<'a>, &'a mut [u32], &'a mut [u8]),
    List(SparseMut<'a>, &'a mut [u32], &'a mut [u32], &'a mut [u8]),
}

struct Layout {
    sections: Vec<Section>,
}

impl Layout {
    fn push<T>(&mut self, tag: u32, n: usize) {
        self.sections.push(Section {
            tag,
            _0: 0,
            offset: 0,
            len: (n * size_of::<T>()) as u64,
        });
    }

    // Places the sections after the header and table, 8-byte aligned; returns the words of the file.
    fn place(&mut self) -> usize {
        let mut at = (size_of::<Header>() + self.sections.len() * size_of::<Section>()) as u64;
        for s in &mut self.sections {
            s.offset = at;
            at = (at + s.len).next_multiple_of(8);
        }
        (at / 8) as usize
    }

    fn into_file(mut self, magic: [u8; 8], counts: [u64; 8]) -> (Vec<u64>, Vec<Section>) {
        let mut words = vec![0u64; self.place()];
        let bytes: &mut [u8] = bytemuck::cast_slice_mut(&mut words);
        let (head, rest) = bytes.split_at_mut(size_of::<Header>());
        head.copy_from_slice(bytemuck::bytes_of(&Header {
            magic,
            version: VERSION,
            sections: self.sections.len() as u32,
            counts,
        }));
        let table = &mut rest[..self.sections.len() * size_of::<Section>()];
        table.copy_from_slice(bytemuck::cast_slice(&self.sections));
        (words, self.sections)
    }
}

// Hands out the sections of a file as disjoint typed slices, in table order.
struct Cutter<'a> {
    rest: &'a mut [u8],
    at: u64,
    sections: std::slice::Iter<'a, Section>,
}

impl<'a> Cutter<'a> {
    fn take<T: Pod>(&mut self) -> &'a mut [T] {
        let s = self.sections.next().expect("a section per take");
        let rest = std::mem::take(&mut self.rest);
        let (_, rest) = rest.split_at_mut((s.offset - self.at) as usize);
        let (out, rest) = rest.split_at_mut(s.len as usize);
        self.rest = rest;
        self.at = s.offset + s.len;
        bytemuck::cast_slice_mut(out)
    }

    fn attrs(&mut self, sizes: &[AttrSize]) -> Vec<AttrMut<'a>> {
        sizes
            .iter()
            .map(|size| {
                if size.values() == 0 {
                    return AttrMut::Null;
                }
                let sparse = SparseMut {
                    valid: self.take(),
                    rank: self.take(),
                };
                match size {
                    AttrSize::Bool { .. } => AttrMut::Bool(sparse, self.take()),
                    AttrSize::Int { .. } => AttrMut::Int(sparse, self.take()),
                    AttrSize::Float { .. } => AttrMut::Float(sparse, self.take()),
                    AttrSize::Str { .. } => AttrMut::Str(sparse, self.take(), self.take()),
                    AttrSize::List { .. } => {
                        AttrMut::List(sparse, self.take(), self.take(), self.take())
                    }
                }
            })
            .collect()
    }
}

fn sparse_words(rows: usize) -> (usize, usize) {
    (rows.div_ceil(64), rows.div_ceil(RANK_ROWS as usize))
}

// The sections of sparse columns over `rows` rows, tagged by `tag(column, part)`.
fn push_attrs(l: &mut Layout, rows: usize, sizes: &[AttrSize], tag: fn(u32, u32) -> u32) {
    let (words, ranks) = sparse_words(rows);
    for (a, size) in (0u32..).zip(sizes) {
        if size.values() == 0 {
            continue;
        }
        l.push::<u64>(tag(a, tag::VALID), words);
        l.push::<u32>(tag(a, tag::RANK), ranks);
        match *size {
            AttrSize::Bool { values } => l.push::<u64>(tag(a, tag::VALUES), values.div_ceil(64)),
            AttrSize::Int { values } => l.push::<i64>(tag(a, tag::VALUES), values),
            AttrSize::Float { values } => l.push::<f64>(tag(a, tag::VALUES), values),
            AttrSize::Str { values, bytes } => {
                l.push::<u32>(tag(a, tag::VALUES), values + 1);
                l.push::<u8>(tag(a, tag::BYTES), bytes);
            }
            AttrSize::List {
                values,
                items,
                bytes,
            } => {
                l.push::<u32>(tag(a, tag::VALUES), values + 1);
                l.push::<u32>(tag(a, tag::ITEMS), items + 1);
                l.push::<u8>(tag(a, tag::BYTES), bytes);
            }
        }
    }
}

impl ShardBuf {
    pub fn new(sizes: &ShardSizes) -> ShardBuf {
        let mut l = Layout {
            sections: Vec::new(),
        };
        l.push::<FeatureRow>(tag::FEATURES, sizes.features + 1);
        l.push::<PartRow>(tag::PARTS, sizes.parts);
        l.push::<PieceRow>(tag::PIECES, sizes.pieces);
        l.push::<[i16; 4]>(tag::BBOX, sizes.pieces);
        l.push::<u64>(tag::CELL_KEYS, sizes.cells);
        l.push::<CellRow>(tag::CELLS, sizes.cells + 1);
        l.push::<ClassRun>(tag::RUNS, sizes.runs);
        l.push::<[i16; 4]>(tag::BLOCK_BBOX, sizes.blocks);
        l.push::<Pos>(tag::XY, sizes.vertices);
        l.push::<KeepZoom>(tag::KEEP, sizes.vertices);
        l.push::<u64>(tag::INTERIOR_KEYS, sizes.interiors);
        l.push::<InteriorRow>(tag::INTERIORS, sizes.interiors);
        l.push::<ClassEntry>(tag::CLASSES, sizes.classes);
        l.push::<u8>(tag::CLASS_BYTES, sizes.class_bytes);
        l.push::<WideRow>(tag::WIDE, sizes.wide);
        let ranges = sizes.ranges > 0;
        if ranges {
            l.push::<u32>(tag::FIRST_RANGE, sizes.features + 1);
            l.push::<RangeRow>(tag::RANGES, sizes.ranges);
            l.push::<u32>(tag::ALONG, sizes.vertices);
        }
        push_attrs(&mut l, sizes.features, &sizes.attrs, tag::attr);
        push_attrs(&mut l, sizes.tuples, &sizes.tuple_attrs, tag::tuple);
        let counts = [
            sizes.features,
            sizes.parts,
            sizes.pieces,
            sizes.cells,
            sizes.vertices,
            sizes.interiors,
            sizes.ranges,
            sizes.tuples,
        ]
        .map(|n| n as u64);
        let (words, sections) = l.into_file(SHARD_MAGIC, counts);
        ShardBuf {
            words,
            sections,
            ranges,
            attrs: sizes.attrs.clone(),
            tuple_attrs: sizes.tuple_attrs.clone(),
        }
    }

    pub fn slices(&mut self) -> ShardMut<'_> {
        let mut c = Cutter {
            rest: bytemuck::cast_slice_mut(&mut self.words),
            at: 0,
            sections: self.sections.iter(),
        };
        let mut s = ShardMut {
            features: c.take(),
            parts: c.take(),
            pieces: c.take(),
            bbox: c.take(),
            cell_keys: c.take(),
            cells: c.take(),
            runs: c.take(),
            blocks: c.take(),
            xy: c.take(),
            keep: c.take(),
            interior_keys: c.take(),
            interiors: c.take(),
            classes: c.take(),
            class_bytes: c.take(),
            wide: c.take(),
            first_range: &mut [],
            ranges: &mut [],
            along: &mut [],
            attrs: Vec::new(),
            tuple_attrs: Vec::new(),
        };
        if self.ranges {
            s.first_range = c.take();
            s.ranges = c.take();
            s.along = c.take();
        }
        s.attrs = c.attrs(&self.attrs);
        s.tuple_attrs = c.attrs(&self.tuple_attrs);
        s
    }

    pub fn bytes(&self) -> &[u8] {
        bytemuck::cast_slice(&self.words)
    }

    // Bytes of the sections with these tags, padding included.
    pub fn section_bytes(&self, tags: impl Fn(u32) -> bool) -> u64 {
        self.sections
            .iter()
            .filter(|s| tags(s.tag))
            .map(|s| s.len.next_multiple_of(8))
            .sum()
    }

    fn header(&self) -> Header {
        *bytemuck::from_bytes(&self.bytes()[..size_of::<Header>()])
    }

    // Section `i` of the table, which `ShardBuf::new` placed with tag `tag`.
    fn section<T: Pod>(&self, i: usize, tag: u32) -> &[T] {
        let s = self.sections[i];
        debug_assert_eq!(s.tag, tag);
        bytemuck::cast_slice(&self.bytes()[s.offset as usize..(s.offset + s.len) as usize])
    }

    fn wide_count(&self) -> u64 {
        self.section::<WideRow>(14, tag::WIDE).len() as u64
    }

    fn cell_keys(&self) -> &[u64] {
        self.section(4, tag::CELL_KEYS)
    }

    // min x, min y, max x, max y of every piece box in grid steps, inclusive. A saturated side,
    // read as two cells from the centre, falls short only where it is not the extreme: the extreme
    // vertex lies in its own cell's piece, whose box there is exact.
    fn bounds(&self) -> [u32; 4] {
        const CELL_STEPS: u32 = 32 - GRID_SHIFT - BASE_LEVEL as u32;
        let (keys, cells) = (self.cell_keys(), self.section::<CellRow>(5, tag::CELLS));
        let bbox = self.section::<[i16; 4]>(3, tag::BBOX);
        let mut b = [i64::MAX, i64::MAX, i64::MIN, i64::MIN];
        for (i, &h) in keys.iter().enumerate() {
            let n = Node::from_hilbert(BASE_LEVEL, h);
            let half = 1i64 << (CELL_STEPS - 1);
            let cx = (i64::from(n.x) << CELL_STEPS) + half;
            let cy = (i64::from(n.y) << CELL_STEPS) + half;
            for q in &bbox[cells[i].piece as usize..cells[i + 1].piece as usize] {
                let at = |c: i64, v: i16| c + 2 * i64::from(v);
                b = [
                    b[0].min(at(cx, q[0])),
                    b[1].min(at(cy, q[1])),
                    b[2].max(at(cx, q[2])),
                    b[3].max(at(cy, q[3])),
                ];
            }
        }
        if b[0] > b[2] {
            return [u32::MAX, u32::MAX, 0, 0];
        }
        let max = [i64::from(GRID_STEPS), i64::from(GRID_STEPS) - 1];
        [
            b[0].clamp(0, max[0]),
            b[1].clamp(0, max[1]),
            b[2].clamp(0, max[0]),
            b[3].clamp(0, max[1]),
        ]
        .map(|v| v as u32)
    }
}

// The derived keeps of one shard: part keep per part, piece keep per piece, block keep per block row.
pub struct KeepBuf {
    words: Vec<u64>,
    sections: Vec<Section>,
}

impl KeepBuf {
    pub fn new(parts: usize, pieces: usize, blocks: usize) -> KeepBuf {
        let mut l = Layout {
            sections: Vec::new(),
        };
        l.push::<KeepZoom>(tag::PART_KEEP, parts);
        l.push::<KeepZoom>(tag::PIECE_KEEP, pieces);
        l.push::<KeepZoom>(tag::BLOCK_KEEP, blocks);
        let counts = [parts as u64, pieces as u64, blocks as u64, 0, 0, 0, 0, 0];
        let (words, sections) = l.into_file(KEEP_MAGIC, counts);
        KeepBuf { words, sections }
    }

    // (part keep, piece keep, block keep).
    pub fn slices(&mut self) -> (&mut [KeepZoom], &mut [KeepZoom], &mut [KeepZoom]) {
        let mut c = Cutter {
            rest: bytemuck::cast_slice_mut(&mut self.words),
            at: 0,
            sections: self.sections.iter(),
        };
        (c.take(), c.take(), c.take())
    }

    pub fn bytes(&self) -> &[u8] {
        bytemuck::cast_slice(&self.words)
    }
}

// Writes shard files from any thread, then the manifest.
pub struct StoreBuilder {
    dir: PathBuf,
}

impl StoreBuilder {
    // Removes an earlier store at `dir`; refuses a non-empty directory that is not a store.
    pub fn create(dir: &Path, datasets: &[DatasetId]) -> Result<StoreBuilder> {
        clear_store(dir)?;
        for ds in datasets {
            for top in ["base", "derived"] {
                let path = dir.join(top).join(ds.to_string());
                std::fs::create_dir_all(&path).map_err(io_err(&path))?;
            }
        }
        Ok(StoreBuilder {
            dir: dir.to_owned(),
        })
    }

    // Hashes both files from memory while writing them.
    pub fn write_shard(
        &self,
        ds: DatasetId,
        name: &str,
        shard: &ShardBuf,
        keep: &KeepBuf,
    ) -> Result<ShardEntry> {
        let ((base, keep_hash), written) = rayon::join(
            || (hash(shard.bytes()), hash(keep.bytes())),
            || {
                for (path, bytes) in [
                    (manifest::shard_path(&self.dir, ds, name), shard.bytes()),
                    (manifest::keep_path(&self.dir, ds, name), keep.bytes()),
                ] {
                    std::fs::write(&path, bytes).map_err(io_err(&path))?;
                }
                Ok(())
            },
        );
        written?;
        let [
            features,
            parts,
            pieces,
            cells,
            vertices,
            interiors,
            ranges,
            tuples,
        ] = shard.header().counts;
        let keys = shard.cell_keys();
        let mut cell_box = [u32::MAX, u32::MAX, 0, 0];
        for &h in keys {
            let n = Node::from_hilbert(BASE_LEVEL, h);
            cell_box = [
                cell_box[0].min(n.x),
                cell_box[1].min(n.y),
                cell_box[2].max(n.x),
                cell_box[3].max(n.y),
            ];
        }
        Ok(ShardEntry {
            name: name.to_owned(),
            features,
            parts,
            pieces,
            cells,
            vertices,
            interiors,
            wide: shard.wide_count(),
            ranges,
            tuples,
            bytes: shard.bytes().len() as u64,
            keep_bytes: keep.bytes().len() as u64,
            hilbert: [
                keys.first().copied().unwrap_or(1),
                keys.last().copied().unwrap_or(0),
            ],
            cell_box,
            bounds: shard.bounds(),
            base,
            keep: keep_hash,
        })
    }

    // Sets id, tiebreak and fact of the given rows of a written shard in place; returns its new base hash.
    #[expect(unsafe_code)]
    pub fn patch_heads(&self, ds: DatasetId, name: &str, rows: &[(u32, Head)]) -> Result<u128> {
        let path = manifest::shard_path(&self.dir, ds, name);
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path)
            .map_err(io_err(&path))?;
        // SAFETY: the shard was written by this builder and nothing else maps it until the manifest is written.
        let mut mmap = unsafe { memmap2::MmapMut::map_mut(&file) }.map_err(io_err(&path))?;
        let (_, sections) = view::sections(&mmap, &path, SHARD_MAGIC)?;
        let s = sections
            .iter()
            .find(|s| s.tag == tag::FEATURES)
            .ok_or_else(|| StoreError::Format {
                path: path.clone(),
                message: "no feature section".to_owned(),
            })?;
        let features: &mut [FeatureRow] =
            bytemuck::cast_slice_mut(&mut mmap[s.offset as usize..(s.offset + s.len) as usize]);
        for &(row, head) in rows {
            let f = &mut features[row as usize];
            (f.id, f.tiebreak, f.fact) = (head.id, head.tiebreak, head.fact);
        }
        mmap.flush().map_err(io_err(&path))?;
        Ok(hash(&mmap))
    }

    // Fills in the roots and writes the manifest, last; returns its bytes.
    pub fn finish(self, manifest: &mut Manifest) -> Result<u64> {
        manifest.seal();
        let bytes = manifest::write(&self.dir, manifest)?;
        let partial = self.dir.join(PARTIAL);
        std::fs::remove_file(&partial).map_err(io_err(&partial))?;
        Ok(bytes)
    }
}

fn hash(bytes: &[u8]) -> u128 {
    let h = blake3::Hasher::new().update_rayon(bytes).finalize();
    u128::from_le_bytes(h.as_bytes()[..16].try_into().expect("16 bytes"))
}

const PARTIAL: &str = ".partial";

fn clear_store(dir: &Path) -> Result<()> {
    let mut owned = Vec::new();
    match std::fs::read_dir(dir) {
        Ok(entries) => {
            for entry in entries {
                let entry = entry.map_err(io_err(dir))?;
                if !entry.file_name().to_string_lossy().starts_with('.') {
                    owned.push(entry.path());
                }
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(io_err(dir)(e)),
    }
    if !owned.is_empty() && !dir.join(manifest::FILE).is_file() && !dir.join(PARTIAL).is_file() {
        return Err(StoreError::Format {
            path: dir.to_owned(),
            message: "not empty and not a store; refusing to write a store here".to_owned(),
        });
    }
    std::fs::create_dir_all(dir).map_err(io_err(dir))?;
    let partial = dir.join(PARTIAL);
    std::fs::write(&partial, b"").map_err(io_err(&partial))?;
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
