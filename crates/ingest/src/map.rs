use std::f64::consts::{PI, TAU};
use std::ops::{Add, Mul, Sub};
use std::sync::Arc;

use arrow_array::cast::AsArray;
use arrow_array::types::Int32Type;
use arrow_array::{
    Array, ArrayRef, BinaryViewArray, DictionaryArray, RecordBatch, StringArray, StringViewArray,
};
use bytemuck::Zeroable;
use kiln_core::{
    BASE_LEVEL, Counter, Counts, DatasetId, GRID_SHIFT, GRID_STEPS, GeomKind, GersId, KeepZoom,
    Node, OvertureType, Pos, Role, Simplify, project_pos, thread_cpu_s, tiebreak, unproject,
};
use kiln_geom::{
    CutScratch, InteriorScratch, KeepScratch, LabelScratch, Part, cut, holds_cell, holds_point,
    interior_nodes, keep_zooms, label_anchor,
};
use kiln_math as math;
use kiln_settings::{AttrKind, Limits};
use kiln_store::PartRole;
use rayon::prelude::*;

use crate::attrs::AttrPath;
use crate::chunk::{
    AttrColumn, Chunk, FeatDesc, InteriorDesc, LineChunk, LineCut, LineRec, NO_CUT, PartDesc,
    PieceDesc, RangedRec, WideDesc,
};
use crate::filter::ClassFilter;
use crate::plan::{LineDataset, MappedDataset, PlannedFile};
use crate::source::Fetched;
use crate::wkb::Wkb;
use crate::{Clock, IngestCtx, IngestError, Result, attrs, strokes, tuple};

const EARTH_RADIUS_M: f64 = 6_371_008.8;
// Metres per world unit at the equator.
const M_PER_UNIT: f64 = TAU * EARTH_RADIUS_M / 4_294_967_296.0;
// ln(1 + 1e-4): the largest log scale error of the flat area that keeps it within 1e-4.
const AREA_LOG_ERROR: f64 = 9.999_500_033_330_834e-5;
// A z13 cell is 2^CELL_SHIFT steps wide.
const CELL_SHIFT: u32 = 32 - GRID_SHIFT - BASE_LEVEL as u32;

// Per main dataset of a file, the chunks of row groups `rgs` in that order, mapped in parallel; `fetched` gives a
// row group's prefetched bytes.
pub(crate) fn map_row_groups(
    ctx: &IngestCtx,
    file: &PlannedFile,
    rgs: &[usize],
    fetched: impl Fn(usize) -> Result<Option<Fetched>> + Sync,
    clock: &Clock,
) -> Result<Vec<Vec<Chunk>>> {
    let mapped = rgs
        .par_iter()
        .map_init(Scratch::default, |s, &rg| {
            let fetched = fetched(rg)?;
            let cpu = thread_cpu_s();
            let mapped = map_row_group(ctx, file, rg, fetched, s, false);
            clock.mapped(file.lead(), thread_cpu_s() - cpu);
            mapped.map(|m| m.chunks)
        })
        .collect::<Result<Vec<_>>>()?;
    let mut per: Vec<Vec<Chunk>> = file
        .mains
        .iter()
        .map(|_| Vec::with_capacity(rgs.len()))
        .collect();
    for chunks in mapped {
        per.iter_mut().zip(chunks).for_each(|(p, c)| p.push(c));
    }
    Ok(per)
}

// Vertices of a row group, estimated from its uncompressed WKB bytes at 16 per coordinate.
pub(crate) fn vertices_in(file: &PlannedFile, rg: usize) -> u64 {
    file.open.row_groups()[rg]
        .columns()
        .iter()
        .find(|c| c.column_path().parts() == ["geometry"])
        .map_or(0, |c| c.uncompressed_size().max(0) as u64 / 16)
}

// One row group read once: a chunk per main dataset (the polygon's rings left in `raw` when asked), and its line records when the file has a line dataset.
pub(crate) struct Mapped {
    pub chunks: Vec<Chunk>,
    pub raw: Raw,
    pub lines: Option<LineChunk>,
}

#[derive(Default)]
pub(crate) struct Scratch {
    wkb: Wkb,
    rings: Vec<Ring>,
    polygons: Vec<Polygon>,
    // By geometry kind: a batch's rows mapped to its dataset, their points when looked up, and its class code table.
    rows: [Vec<u32>; 3],
    points: [Vec<Option<Pos>>; 3],
    classes: [Vec<u16>; 3],
    // By geometry kind, parallel to `classes`: whether the dataset's filter keeps a class key, once known.
    kept: [Vec<Option<bool>>; 3],
    // By geometry kind: the (subtype, class) dictionaries the table and `kept` hold codes for, within one row group.
    dicts: [Option<[Option<ArrayRef>; 2]>; 3],
    value: Vec<u8>,
    shape: Shaper,
    label: Labeler,
    join: JoinScratch,
    pieces: JoinPieces,
}

// A polygon feature's label anchor: each polygon's area, and the largest one's rings gathered.
#[derive(Default)]
struct Labeler {
    areas: Vec<f64>,
    xy: Vec<Pos>,
    ends: Vec<u32>,
    scratch: LabelScratch,
}

impl Labeler {
    // The anchor of the largest polygon.
    fn anchor(&mut self, xy: &[Pos], rings: &[Ring], polygons: &[Polygon]) -> Pos {
        let largest = self
            .largest(xy, rings, polygons, None)
            .expect("a mapped polygon feature has a polygon");
        self.gather(xy, rings, &polygons[largest]);
        label_anchor(&self.xy, &self.ends, &mut self.scratch)
    }

    // The largest polygon whose box meets the extent, by area, ties to the smaller Hilbert index of its first vertex.
    fn largest(
        &self,
        xy: &[Pos],
        rings: &[Ring],
        polygons: &[Polygon],
        extent: Option<[Pos; 2]>,
    ) -> Option<usize> {
        let first = |p: &Polygon| tiebreak(xy[rings[p.rings.start].start as usize]);
        let meets = |p: &Polygon| {
            extent.is_none_or(|[lo, hi]| (0..2).all(|i| p.lo[i] <= hi[i] && lo[i] <= p.hi[i]))
        };
        let (largest, _) = self
            .areas
            .iter()
            .zip(polygons)
            .enumerate()
            .filter(|(_, (_, p))| meets(p))
            .min_by(|(_, (a, p)), (_, (b, q))| {
                b.total_cmp(a).then_with(|| first(p).cmp(&first(q)))
            })?;
        Some(largest)
    }

    // The polygon's rings into `xy` and `ends`, outer first.
    fn gather(&mut self, xy: &[Pos], rings: &[Ring], polygon: &Polygon) {
        self.xy.clear();
        self.ends.clear();
        for r in &rings[polygon.rings.clone()] {
            self.xy
                .extend_from_slice(&xy[r.start as usize..r.end as usize]);
            self.ends.push(self.xy.len() as u32);
        }
    }
}

// A row group's chunk of one point or polygon dataset being mapped.
struct Main<'a> {
    ds: &'a MappedDataset,
    chunk: Chunk,
}

// A row group's line records being mapped: columns of `attributes` and of whole-value range attributes, by line row.
struct LineState<'a> {
    ds: &'a LineDataset,
    chunk: LineChunk,
    attrs: Vec<AttrColumn>,
    whole: Vec<Option<AttrColumn>>,
    rows: u32,
}

// Cleaned, oriented rings of a chunk's parts in part order, each closed by repeating its first vertex.
#[derive(Debug, Default)]
pub(crate) struct Raw {
    pub xy: Vec<Pos>,
    pub ends: Vec<u32>,
    // Per part: an outer ring whose polygon holds a whole z13 cell.
    pub holds: Vec<bool>,
}

impl Raw {
    pub fn bytes(&self) -> u64 {
        (size_of_val(self.xy.as_slice()) + size_of_val(self.ends.as_slice()) + self.holds.len())
            as u64
    }

    #[inline]
    pub fn span(&self, part: u32) -> std::ops::Range<usize> {
        let p = part as usize;
        let start = if p == 0 { 0 } else { self.ends[p - 1] as usize };
        start..self.ends[p] as usize
    }
}

#[derive(Default)]
pub(crate) struct Shaper {
    keep: Vec<KeepZoom>,
    xy: Vec<Pos>,
    index: Vec<u32>,
    stored_keep: Vec<KeepZoom>,
    polygon_xy: Vec<Pos>,
    polygon_ends: Vec<u32>,
    nodes: Vec<Node>,
    keep_scratch: KeepScratch,
    cut: CutScratch,
    interior: InteriorScratch,
    anchors: Vec<u32>,
    numbers: Vec<u32>,
}

impl Shaper {
    fn polygon_start(&mut self) {
        self.polygon_xy.clear();
        self.polygon_ends.clear();
    }

    // One ring: keep-zooms with its anchors, the vertices present at `store`, cut into z13 pieces; at = [local, part, class].
    #[expect(clippy::too_many_arguments)]
    fn ring(
        &mut self,
        chunk: &mut Chunk,
        simplify: Simplify,
        xy: &[Pos],
        anchors: &[u32],
        tolerance_px: f64,
        store: KeepZoom,
        at: [u32; 3],
        interiors: bool,
    ) {
        self.part(
            chunk,
            simplify,
            xy,
            anchors,
            &[],
            true,
            tolerance_px,
            store,
            at,
        );
        if interiors {
            self.polygon_xy.extend_from_slice(&self.xy);
            self.polygon_ends.push(self.polygon_xy.len() as u32);
        }
    }

    // One stroke with its ends pinned and its range starts always stored at their own keep-zooms: cut as a ring is,
    // its vertices numbered as stored; `starts` (ascending) become stored numbers.
    #[expect(clippy::too_many_arguments)]
    pub fn line(
        &mut self,
        chunk: &mut Chunk,
        simplify: Simplify,
        xy: &[Pos],
        starts: &mut [u32],
        tolerance_px: f64,
        store: KeepZoom,
        at: [u32; 3],
    ) {
        self.part(
            chunk,
            simplify,
            xy,
            &[],
            starts,
            false,
            tolerance_px,
            store,
            at,
        );
        for s in starts {
            *s = self.index.partition_point(|&i| i < *s) as u32;
        }
    }

    // Vertices present at `store` after the last `line`.
    pub fn stored(&self) -> usize {
        self.xy.len()
    }

    // A ring's vertices keep their part-vertex numbers; a stroke's are numbered as stored.
    #[expect(clippy::too_many_arguments)]
    fn part(
        &mut self,
        chunk: &mut Chunk,
        simplify: Simplify,
        xy: &[Pos],
        anchors: &[u32],
        always: &[u32],
        closed: bool,
        tolerance_px: f64,
        store: KeepZoom,
        [local, part, class]: [u32; 3],
    ) {
        self.keep.clear();
        keep_zooms(
            simplify,
            xy,
            closed,
            anchors,
            tolerance_px,
            store,
            &mut self.keep_scratch,
            &mut self.keep,
        );
        self.xy.clear();
        self.index.clear();
        self.stored_keep.clear();
        let mut always = always.iter().peekable();
        for ((i, &p), &k) in (0u32..).zip(xy).zip(&self.keep) {
            while always.next_if(|&&a| a < i).is_some() {}
            let forced = always.peek() == Some(&&i);
            if k.present(store) || forced {
                self.xy.push(p);
                self.index.push(i);
                self.stored_keep.push(k);
            }
        }
        let counts = &mut chunk.counts;
        counts[Counter::VerticesStored] += self.xy.len() as u64;
        counts[Counter::VerticesNeverKept] += (xy.len() - self.xy.len()) as u64;
        let index = if closed {
            &self.index[..]
        } else {
            let n = self.xy.len();
            let from = self.numbers.len() as u32;
            self.numbers.extend(from..n.max(from as usize) as u32);
            &self.numbers[..n]
        };
        cut(
            Part {
                xy: &self.xy,
                index,
                keep: &self.stored_keep,
                closed,
            },
            BASE_LEVEL,
            &mut self.cut,
            &mut chunk.xy,
            &mut chunk.keep,
        );
        let pieces = &self.cut.pieces;
        if pieces.len() > 1 {
            counts[Counter::PiecesCut] += pieces.len() as u64;
        }
        let flags = if pieces.len() == 1 {
            PieceDesc::WHOLE
        } else {
            0
        };
        for piece in pieces {
            counts[Counter::StaircaseEntries] += u64::from(piece.left + piece.right);
            let (start, end) = (piece.start as usize, piece.end as usize);
            chunk.pieces.push(PieceDesc {
                cell: cell_node(piece.cell).hilbert() as u32,
                local,
                part,
                offset: piece.offset,
                vertex: piece.start,
                count: piece.end - piece.start,
                left: piece.left,
                right: piece.right,
                class: class as u16,
                flags,
                bbox: piece_bbox(piece.cell, &chunk.xy[start..end]),
            });
        }
    }

    fn interiors(&mut self, chunk: &mut Chunk, local: u32, outer_part: u32) {
        self.nodes.clear();
        interior_nodes(
            &self.polygon_xy,
            &self.polygon_ends,
            BASE_LEVEL,
            &mut self.interior,
            &mut self.nodes,
        );
        chunk.counts[Counter::InteriorNodes] += self.nodes.len() as u64;
        chunk
            .interiors
            .extend(self.nodes.iter().map(|n| InteriorDesc {
                key: (n.hilbert() << (2 * (BASE_LEVEL - n.z)) << 8) | u64::from(n.z),
                local,
                part: outer_part,
            }));
    }
}

// A feature's pieces from `first_piece` on: the LOCAL flag and their counts.
pub(crate) fn finish_pieces(chunk: &mut Chunk, first_piece: usize) {
    let pieces = &mut chunk.pieces[first_piece..];
    if pieces.iter().all(|p| p.cell == pieces[0].cell) {
        pieces.iter_mut().for_each(|p| p.flags |= PieceDesc::LOCAL);
    }
    let counts = &mut chunk.counts;
    counts[Counter::PiecesMapped] += pieces.len() as u64;
    counts[Counter::VerticesMapped] += pieces.iter().map(|p| u64::from(p.count)).sum::<u64>();
}

// A polygon feature's box over every vertex of its pieces from `first_piece` on, recorded unless they are LOCAL.
fn record_wide(chunk: &mut Chunk, feature: usize, first_piece: usize) {
    let pieces = &chunk.pieces[first_piece..];
    if pieces
        .first()
        .is_none_or(|p| p.flags & PieceDesc::LOCAL != 0)
    {
        return;
    }
    let (lo, hi) = pieces
        .iter()
        .flat_map(|p| &chunk.xy[p.vertex as usize..(p.vertex + p.count) as usize])
        .fold(([u32::MAX; 2], [0; 2]), |(lo, hi), p| {
            (
                [lo[0].min(p[0]), lo[1].min(p[1])],
                [hi[0].max(p[0]), hi[1].max(p[1])],
            )
        });
    chunk.wide.push(WideDesc {
        feature: feature as u32,
        lo,
        hi,
    });
}

// Shapes a chunk mapped by `map_raw`: anchors where a ring's segment tokens change and at `pins` (raw vertices,
// ascending), then each ring as the plain path does; `keep` gets each raw vertex's keep-zoom.
#[expect(clippy::too_many_arguments)]
pub(crate) fn shape_raw(
    limits: &Limits,
    simplify: Simplify,
    chunk: &mut Chunk,
    raw: &Raw,
    tokens: &[u64],
    pins: &[u32],
    s: &mut Shaper,
    mut keep: Option<&mut Vec<KeepZoom>>,
) {
    let store = KeepZoom::threshold(limits.max_zoom, 1.0);
    let mut anchors = std::mem::take(&mut s.anchors);
    chunk.xy.reserve(raw.xy.len());
    chunk.keep.reserve(raw.xy.len());
    let (mut junctions, mut bare, mut vertices) = (0, 0, 0);
    for f in 0..chunk.features.len() {
        let FeatDesc {
            local,
            part: first,
            parts,
            class,
            ..
        } = chunk.features[f];
        let first_piece = chunk.pieces.len();
        let mut open: Option<u32> = None;
        for p in first..first + parts {
            let PartDesc { polygon, .. } = chunk.parts[p as usize];
            let part = p - first;
            if polygon == part {
                if let Some(outer) = open.take() {
                    s.interiors(chunk, local, outer);
                }
                s.polygon_start();
            }
            let interiors = raw.holds[(first + polygon) as usize];
            let span = raw.span(p);
            let n = span.len() - 1;
            let xy = &raw.xy[span.start..span.start + n];
            let t = &tokens[span.start..span.start + n];
            anchors.clear();
            let mut prev = t[n - 1];
            for (i, &cur) in (0u32..).zip(t) {
                if cur != prev {
                    anchors.push(i);
                }
                prev = cur;
            }
            let from = pins.partition_point(|&v| (v as usize) < span.start);
            let to = pins.partition_point(|&v| (v as usize) < span.start + n);
            if from < to {
                anchors.extend(pins[from..to].iter().map(|&v| v - span.start as u32));
                anchors.sort_unstable();
                anchors.dedup();
            }
            junctions += anchors.len() as u64;
            bare += u64::from(anchors.is_empty());
            vertices += n as u64;
            s.ring(
                chunk,
                simplify,
                xy,
                &anchors,
                limits.finest_tolerance_px,
                store,
                [local, part, u32::from(class)],
                interiors,
            );
            if let Some(keep) = keep.as_deref_mut() {
                keep.extend_from_slice(&s.keep);
                keep.push(s.keep[0]);
            }
            if interiors && polygon == part {
                open = Some(part);
            }
        }
        if let Some(outer) = open {
            s.interiors(chunk, local, outer);
        }
        finish_pieces(chunk, first_piece);
        record_wide(chunk, f, first_piece);
    }
    s.anchors = anchors;
    let counts = &mut chunk.counts;
    counts[Counter::SharedJunctions] += junctions;
    counts[Counter::SharedRingsNoJunction] += bare;
    counts[Counter::SharedVertices] += vertices;
    chunk.counts[Counter::ChunkBytes] = chunk.bytes();
}

pub(crate) struct Ring {
    pub start: u32,
    pub end: u32,
    pub outer: bool,
    // Planar area in world units^2.
    pub size: f64,
}

pub(crate) struct Polygon {
    pub rings: std::ops::Range<usize>,
    pub lo: Pos,
    pub hi: Pos,
}

pub(crate) fn map_row_group(
    ctx: &IngestCtx,
    file: &PlannedFile,
    rg: usize,
    fetched: Option<Fetched>,
    s: &mut Scratch,
    raw: bool,
) -> Result<Mapped> {
    let meta = &file.open.row_groups()[rg];
    let rows = meta.num_rows() as usize;
    let vertices = vertices_in(file, rg) as usize;
    let natives = file.mains.iter().filter(|ds| ds.id.role == Role::Native);
    let mut represent = [false; 3];
    for ds in natives.chain(file.line.as_ref().map(|l| &l.ds)) {
        represent[ds.id.kind as usize] = file.open.file.ty != OvertureType::Division
            && ds.attrs.iter().any(|a| a.ancestor.is_some());
    }
    let mut m = Mapper {
        ctx,
        file,
        mains: file
            .mains
            .iter()
            .enumerate()
            .map(|(i, ds)| {
                // The lead reserves for the whole row group; another main grows with its rows.
                let (rows, vertices) = match i {
                    0 if raw => (rows, 0),
                    0 => (rows, vertices),
                    _ => (0, 0),
                };
                Main {
                    ds,
                    chunk: Chunk::new(&ds.attrs, rows, vertices),
                }
            })
            .collect(),
        label: file.mains.iter().position(|ds| ds.id.role == Role::Label),
        extent: ctx.opts.bbox.map(|b| {
            [
                project_pos(b.min_lon, b.max_lat),
                project_pos(b.max_lon, b.min_lat),
            ]
        }),
        represent,
        store: KeepZoom::threshold(ctx.opts.settings.limits.max_zoom, 1.0),
        raw: raw.then(|| Raw {
            xy: Vec::with_capacity(vertices),
            ..Raw::default()
        }),
        line: file.line.as_ref().map(|ds| LineState {
            ds,
            chunk: LineChunk::default(),
            attrs: ds
                .ds
                .attrs
                .iter()
                .map(|a| AttrColumn::new(a.kind, rows))
                .collect(),
            whole: ds
                .ranged
                .iter()
                .map(|a| (!ruled(a.kind)).then(|| AttrColumn::new(a.kind, rows)))
                .collect(),
            rows: 0,
        }),
        s,
    };
    m.s.dicts = Default::default();
    let mut local = 0;
    for batch in file.open.read(rg, file.mask.clone(), fetched)? {
        let batch = batch
            .map_err(|e| IngestError::Source(format!("{}: {e}", file.open.file.location.name())))?;
        m.batch(&batch, local)?;
        local += batch.num_rows() as u32;
    }
    // A label row is its polygon's row: the same features in order, so the same columns and class codes.
    if let (Some(l), Some(p)) = (m.label, m.main(GeomKind::Polygon)) {
        let polygon = &m.mains[p].chunk;
        let (attrs, classes) = (polygon.attrs.clone(), polygon.classes.clone());
        let label = &mut m.mains[l].chunk;
        (label.attrs, label.classes) = (attrs, classes);
    }
    let lines = m.line.map(|l| l.finish(&mut m.s.value));
    let chunks = m
        .mains
        .into_iter()
        .map(|Main { mut chunk, .. }| {
            chunk.counts[Counter::ChunkBytes] = chunk.bytes();
            chunk
        })
        .collect();
    Ok(Mapped {
        chunks,
        raw: m.raw.unwrap_or_default(),
        lines,
    })
}

fn ruled(kind: AttrKind) -> bool {
    matches!(
        kind,
        AttrKind::Flags | AttrKind::RulesInt | AttrKind::RulesString
    )
}

impl LineState<'_> {
    // Tuple heads and ranged values per line row.
    fn finish(mut self, scratch: &mut Vec<u8>) -> LineChunk {
        let rows = self.rows as usize;
        let c = &mut self.chunk;
        let kinds: Vec<AttrKind> = self.ds.ds.attrs.iter().map(|a| a.kind).collect();
        tuple::encode_rows(&kinds, &self.attrs, rows, &mut c.head, &mut c.head_ends);
        for ((attr, col), path) in (0u16..).zip(&self.whole).zip(&self.ds.ranged) {
            let Some(col) = col else {
                continue;
            };
            let (ranged, values) = (&mut c.ranged, &mut c.values);
            tuple::each_value(col, path.kind, rows, scratch, |row, v| {
                ranged.push(RangedRec {
                    between: [0.0, 1.0],
                    value: values.len() as u32,
                    len: v.len() as u32,
                    row: row as u32,
                    attr,
                    whole: 1,
                });
                values.extend_from_slice(v);
            });
        }
        let mut ends = vec![0u32; rows];
        for r in &c.ranged {
            ends[r.row as usize] += 1;
        }
        let mut at = 0;
        for e in &mut ends {
            (*e, at) = (at, at + *e);
        }
        let mut grouped = vec![RangedRec::zeroed(); c.ranged.len()];
        for r in &c.ranged {
            let e = &mut ends[r.row as usize];
            grouped[*e as usize] = *r;
            *e += 1;
        }
        c.ranged = grouped;
        c.ranged_ends = ends;
        c.counts[Counter::ChunkBytes] = (size_of_val(c.lines.as_slice())
            + size_of_val(c.cuts.as_slice())
            + size_of_val(c.xy.as_slice())
            + c.head.len()
            + size_of_val(c.ranged.as_slice())
            + c.values.len()
            + size_of_val(c.ways.as_slice())
            + size_of_val(c.refs.as_slice())) as u64;
        self.chunk
    }
}

struct Mapper<'a> {
    ctx: &'a IngestCtx,
    file: &'a PlannedFile,
    mains: Vec<Main<'a>>,
    // The main of the polygon's label dataset, whose chunk gets one point per polygon feature.
    label: Option<usize>,
    // The job's bbox in grid steps, inclusive.
    extent: Option<[Pos; 2]>,
    // By geometry kind: whether its dataset looks its rows' country up at a representative point.
    represent: [bool; 3],
    store: KeepZoom,
    raw: Option<Raw>,
    line: Option<LineState<'a>>,
    s: &'a mut Scratch,
}

impl Mapper<'_> {
    fn batch(&mut self, batch: &RecordBatch, local: u32) -> Result<()> {
        let column = |name: &str| {
            batch.column_by_name(name).ok_or_else(|| {
                let file = self.file.open.file.location.name();
                IngestError::Source(format!("{file}: no `{name}` column"))
            })
        };
        let bad = |name: &str| {
            let file = self.file.open.file.location.name();
            IngestError::Source(format!("{file}: `{name}` has an unexpected type"))
        };
        let ids = column("id")?
            .as_string_view_opt()
            .ok_or_else(|| bad("id"))?;
        let geometry = column("geometry")?
            .as_binary_view_opt()
            .ok_or_else(|| bad("geometry"))?;
        let file = self.file;
        let mut classes: [Option<Classes>; 3] = Default::default();
        let natives = file.mains.iter().filter(|ds| ds.id.role == Role::Native);
        for ds in natives.chain(file.line.as_ref().map(|l| &l.ds)) {
            let [subtype, class] = ds.key.each_ref().map(|p| {
                batch
                    .column_by_name(&p.root)
                    .and_then(|c| attrs::descend(c, &p.tail))
                    .map(|(leaf, _)| leaf)
            });
            let kind = ds.id.kind as usize;
            classes[kind] = Some(
                Classes::new(
                    subtype,
                    class,
                    ds.filter.as_ref(),
                    &mut self.s.classes[kind],
                    &mut self.s.kept[kind],
                    &mut self.s.dicts[kind],
                )
                .ok_or_else(|| bad(&ds.key.each_ref().map(AttrPath::dotted).join(" or ")))?,
            );
        }
        let too_many = || IngestError::Source("more than 65535 classes in a row group".into());
        self.s.rows.iter_mut().for_each(Vec::clear);
        self.s.points.iter_mut().for_each(Vec::clear);
        for row in 0..batch.num_rows() {
            let read = match self.feature(row, ids, geometry, &classes) {
                Ok((id, kind)) => {
                    let k = kind as usize;
                    let classes = classes[k]
                        .as_ref()
                        .expect("rows are routed to a mapped kind");
                    let local = local + row as u32;
                    match kind {
                        GeomKind::Line => {
                            let line = self.line.as_mut().expect("a line row has a line dataset");
                            let class = classes
                                .code(row, &mut self.s.classes[k], &mut line.chunk.classes)
                                .ok_or_else(too_many)?;
                            let join = self.ctx.opts.settings.limits.stroke_join_level;
                            let s = &mut *self.s;
                            line.feature(&s.wkb, &mut s.join, &mut s.pieces, id, class, join);
                        }
                        _ => {
                            let m = self.main(kind).expect("a mapped row has a dataset");
                            let class = classes
                                .code(
                                    row,
                                    &mut self.s.classes[k],
                                    &mut self.mains[m].chunk.classes,
                                )
                                .ok_or_else(too_many)?;
                            match kind {
                                GeomKind::Point => self.point_feature(m, local, id, class),
                                _ => self.polygon_feature(m, local, id, class),
                            }
                        }
                    }
                    self.s.rows[k].push(row as u32);
                    if self.represent[k] {
                        let point = self.representative(kind);
                        self.s.points[k].push(point);
                    }
                    Some(kind)
                }
                Err((reason, kind)) => {
                    self.counts(kind)[reason] += 1;
                    kind
                }
            };
            self.counts(read)[Counter::FeaturesRead] += 1;
        }
        // Each mapped row added one feature or line row, so a column's first new row is its count less the batch's.
        for main in self
            .mains
            .iter_mut()
            .filter(|m| m.ds.id.role == Role::Native)
        {
            let k = main.ds.id.kind as usize;
            let rows = &self.s.rows[k];
            let first = main.chunk.features.len() - rows.len();
            for (path, col) in main.ds.attrs.iter().zip(&mut main.chunk.attrs) {
                if path.ancestor.is_none() {
                    attrs::gather(batch, path, rows, first, col);
                }
            }
            let (points, chunk) = (&self.s.points[k], &mut main.chunk);
            let (cols, counts) = (&mut chunk.attrs, &mut chunk.counts);
            let paths = &main.ds.attrs;
            ancestors(
                self.ctx, file, batch, paths, rows, points, first, cols, counts,
            );
        }
        if let Some(line) = self.line.as_mut() {
            let k = GeomKind::Line as usize;
            let rows = &self.s.rows[k];
            let first = line.rows as usize - rows.len();
            for (path, col) in line.ds.ds.attrs.iter().zip(&mut line.attrs) {
                if path.ancestor.is_none() {
                    attrs::gather(batch, path, rows, first, col);
                }
            }
            let (points, paths) = (&self.s.points[k], &line.ds.ds.attrs);
            let (cols, counts) = (&mut line.attrs, &mut line.chunk.counts);
            ancestors(
                self.ctx, file, batch, paths, rows, points, first, cols, counts,
            );
            if let Some(centre) = &line.ds.centre {
                let chunk = &mut line.chunk;
                attrs::gather_ways(batch, centre, rows, &mut chunk.ways, &mut chunk.refs);
            }
            for ((attr, path), whole) in (0u16..).zip(&line.ds.ranged).zip(&mut line.whole) {
                match whole {
                    Some(col) => attrs::gather(batch, path, rows, first, col),
                    None => attrs::gather_rules(
                        batch,
                        path,
                        rows,
                        first,
                        attr,
                        &mut line.chunk.ranged,
                        &mut line.chunk.values,
                    ),
                }
            }
        }
        Ok(())
    }

    // A point of the feature just mapped inside the extent: a point's first; a line's middle vertex, else the middle of
    // its first stretch; a polygon's largest part's box centre, else its label anchor, else its middle outer vertex.
    fn representative(&mut self, kind: GeomKind) -> Option<Pos> {
        let extent = self.extent;
        let inside =
            |p: &Pos| extent.is_none_or(|[lo, hi]| (0..2).all(|i| lo[i] <= p[i] && p[i] <= hi[i]));
        let middle = |xy: &[Pos]| {
            let n = xy.iter().filter(|p| inside(p)).count();
            xy.iter().copied().filter(inside).nth(n / 2)
        };
        let Scratch {
            wkb,
            rings,
            polygons,
            label,
            ..
        } = &mut *self.s;
        match kind {
            GeomKind::Point => wkb.xy.iter().copied().find(inside),
            GeomKind::Line => middle(&wkb.xy).or_else(|| {
                let [lo, hi] = extent?;
                (0..wkb.rings.len())
                    .flat_map(|k| wkb.part(k).windows(2))
                    .find_map(|w| stretch_middle(w[0], w[1], lo, hi))
            }),
            GeomKind::Polygon => {
                let p = &polygons[label.largest(&wkb.xy, rings, polygons, extent)?];
                let (lo, hi) = match extent {
                    Some([lo, hi]) => (
                        [p.lo[0].max(lo[0]), p.lo[1].max(lo[1])],
                        [p.hi[0].min(hi[0]), p.hi[1].min(hi[1])],
                    ),
                    None => (p.lo, p.hi),
                };
                let centre = [lo[0] + (hi[0] - lo[0]) / 2, lo[1] + (hi[1] - lo[1]) / 2];
                label.gather(&wkb.xy, rings, p);
                if holds_point(&label.xy, &label.ends, centre) {
                    return Some(centre);
                }
                let anchor = label_anchor(&label.xy, &label.ends, &mut label.scratch);
                if inside(&anchor) {
                    return Some(anchor);
                }
                middle(&label.xy[..label.ends[0] as usize])
            }
        }
    }

    // The index of the native main dataset of a point or polygon kind.
    fn main(&self, kind: GeomKind) -> Option<usize> {
        self.mains
            .iter()
            .position(|m| m.ds.id == DatasetId::new(m.ds.id.ty, kind))
    }

    // The counts a row of `kind` is read into: its dataset's, else the file's lead.
    fn counts(&mut self, kind: Option<GeomKind>) -> &mut Counts {
        let main = match kind {
            Some(GeomKind::Line) if self.line.is_some() => None,
            _ if self.mains.is_empty() => None,
            kind => Some(kind.and_then(|k| self.main(k)).unwrap_or(0)),
        };
        match main {
            Some(m) => &mut self.mains[m].chunk.counts,
            None => {
                let line = self.line.as_mut().expect("a planned file maps a dataset");
                &mut line.chunk.counts
            }
        }
    }

    // The feature's id and geometry kind, or why it is dropped with its kind when known.
    fn feature(
        &mut self,
        row: usize,
        ids: &StringViewArray,
        geometry: &BinaryViewArray,
        classes: &[Option<Classes>; 3],
    ) -> Result<(GersId, GeomKind), (Counter, Option<GeomKind>)> {
        let wkb = geometry
            .is_valid(row)
            .then(|| geometry.value(row))
            .ok_or((Counter::DroppedBadGeometry, None))?;
        let kind = Wkb::kind(wkb).ok_or((Counter::DroppedBadGeometry, None))?;
        let drop = |reason| (reason, Some(kind));
        let mapped = match kind {
            GeomKind::Line => self.line.is_some(),
            _ => self.main(kind).is_some(),
        };
        if !mapped {
            return Err(drop(Counter::DroppedOtherKind));
        }
        let k = kind as usize;
        let classes = classes[k]
            .as_ref()
            .expect("rows are routed to a mapped kind");
        if !classes.keeps(row, &mut self.s.kept[k]) {
            return Err(drop(Counter::DroppedFiltered));
        }
        let id = ids
            .is_valid(row)
            .then(|| GersId::parse(ids.value(row).as_bytes()))
            .flatten()
            .ok_or(drop(Counter::DroppedBadId))?;
        if self.s.wkb.decode(wkb).is_none() {
            return Err(drop(Counter::DroppedBadGeometry));
        }
        if self
            .ctx
            .opts
            .bbox
            .is_some_and(|b| !self.s.wkb.intersects(&b))
        {
            return Err(drop(Counter::DroppedOutsideExtent));
        }
        let kept = match kind {
            GeomKind::Point => !self.s.wkb.xy.is_empty(),
            GeomKind::Line => {
                let w = &self.s.wkb;
                (0..w.rings.len()).any(|k| w.part(k).len() >= 2)
            }
            GeomKind::Polygon => self.clean(),
        };
        if !kept {
            return Err(drop(Counter::DroppedDegenerate));
        }
        Ok((id, kind))
    }

    fn clean(&mut self) -> bool {
        let s = &mut *self.s;
        clean(&mut s.wkb, &mut s.rings, &mut s.polygons)
    }

    fn polygon_feature(&mut self, main: usize, local: u32, id: GersId, class: u16) {
        let limits = &self.ctx.opts.settings.limits;
        let store = self.store;
        let Mapper {
            mains,
            s,
            raw,
            label,
            ..
        } = self;
        let simplify = mains[main].ds.simplify;
        let chunk = &mut mains[main].chunk;
        let Scratch {
            wkb,
            rings: all,
            polygons,
            shape,
            label: labeler,
            ..
        } = &mut **s;
        labeler.areas.clear();
        let first_part = chunk.parts.len() as u32;
        let first_piece = chunk.pieces.len();
        let tiebreak = tiebreak(wkb.xy[all[0].start as usize]);
        let mut area = 0.0;
        for polygon in polygons.iter() {
            let rings = &all[polygon.rings.clone()];
            let polygon_m2 = polygon_area(&wkb.xy, rings, polygon);
            area += polygon_m2;
            labeler.areas.push(polygon_m2);
            let interiors = holds_cell(polygon.lo, polygon.hi, BASE_LEVEL);
            shape.polygon_start();
            let outer_part = chunk.parts.len() as u32 - first_part;
            for ring in rings {
                let part = chunk.parts.len() as u32 - first_part;
                let xy = &wkb.xy[ring.start as usize..ring.end as usize];
                match raw {
                    Some(raw) => {
                        raw.xy.extend_from_slice(xy);
                        raw.xy.push(xy[0]);
                        raw.ends.push(raw.xy.len() as u32);
                        raw.holds.push(interiors && ring.outer);
                    }
                    None => shape.ring(
                        chunk,
                        simplify,
                        xy,
                        &[],
                        limits.finest_tolerance_px,
                        store,
                        [local, part, u32::from(class)],
                        interiors,
                    ),
                }
                chunk.parts.push(PartDesc {
                    size: ring.size,
                    polygon: outer_part,
                    keep: KeepZoom::from_area(ring.size, limits.size_floor_px),
                    role: if ring.outer {
                        PartRole::Outer
                    } else {
                        PartRole::Inner
                    } as u8,
                    _0: 0,
                });
            }
            if interiors && raw.is_none() {
                shape.interiors(chunk, local, outer_part);
            }
        }
        if raw.is_none() {
            finish_pieces(chunk, first_piece);
            record_wide(chunk, chunk.features.len(), first_piece);
        }
        let parts = chunk.parts.len() as u32 - first_part;
        let counts = &mut chunk.counts;
        counts[Counter::FeaturesMapped] += 1;
        counts[Counter::PartsMapped] += u64::from(parts);
        counts[Counter::PolygonsMapped] += polygons.len() as u64;
        counts[Counter::VerticesRead] += wkb.coords;
        chunk.features.push(FeatDesc {
            id: [id.0 as u64, (id.0 >> 64) as u64],
            tiebreak,
            fact: area.max(0.0),
            local,
            part: first_part,
            parts,
            range: 0,
            ranges: 0,
            source_part: 0,
            class,
            _0: 0,
            piece: 0,
        });
        if let Some(l) = *label {
            let anchor = labeler.anchor(&wkb.xy, all, polygons);
            push_points(
                &mut mains[l].chunk,
                &[anchor],
                local,
                id,
                class,
                area.max(0.0),
            );
        }
    }

    fn point_feature(&mut self, main: usize, local: u32, id: GersId, class: u16) {
        let chunk = &mut self.mains[main].chunk;
        push_points(chunk, &self.s.wkb.xy, local, id, class, 0.0);
        chunk.counts[Counter::VerticesRead] += self.s.wkb.coords;
    }
}

// The ancestor columns among `paths` of `rows` (rows[0] is feature or line row `first`): a division's from its
// hierarchies, any other type's by the country at each row's point.
#[expect(clippy::too_many_arguments)]
fn ancestors(
    ctx: &IngestCtx,
    file: &PlannedFile,
    batch: &RecordBatch,
    paths: &[AttrPath],
    rows: &[u32],
    points: &[Option<Pos>],
    first: usize,
    cols: &mut [AttrColumn],
    counts: &mut Counts,
) {
    if paths.iter().all(|p| p.ancestor.is_none()) {
        return;
    }
    let countries = ctx
        .countries
        .as_ref()
        .expect("listed ancestors load the countries");
    if file.open.file.ty == OvertureType::Division {
        let prefer = &ctx.opts.settings.disputes.prefer;
        attrs::gather_hierarchy(batch, paths, rows, first, countries, prefer, cols, counts);
    } else {
        attrs::fill_country(points, first, countries, paths, cols, counts);
    }
}

// The middle of the stretch of segment a-b inside the box lo..=hi, rounded into it; None when it misses the box.
fn stretch_middle(a: Pos, b: Pos, lo: Pos, hi: Pos) -> Option<Pos> {
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for i in 0..2 {
        let (from, d) = (f64::from(a[i]), f64::from(b[i]) - f64::from(a[i]));
        let (l, h) = (f64::from(lo[i]), f64::from(hi[i]));
        if d == 0.0 {
            if from < l || from > h {
                return None;
            }
            continue;
        }
        let (s, e) = ((l - from) / d, (h - from) / d);
        t0 = t0.max(s.min(e));
        t1 = t1.min(s.max(e));
    }
    (t0 <= t1).then(|| {
        let t = (t0 + t1) / 2.0;
        [0, 1].map(|i| {
            let v = f64::from(a[i]) + t * (f64::from(b[i]) - f64::from(a[i]));
            (v.round() as u32).clamp(lo[i], hi[i])
        })
    })
}

// One point feature: a part, piece and vertex per point, present from zoom 0; the east edge is stored as the west edge.
fn push_points(chunk: &mut Chunk, xy: &[Pos], local: u32, id: GersId, class: u16, fact: f64) {
    let first_part = chunk.parts.len() as u32;
    let first_piece = chunk.pieces.len();
    for (part, &[x, y]) in (0u32..).zip(xy) {
        let p = [x % GRID_STEPS, y];
        let cell = [p[0] >> CELL_SHIFT, p[1] >> CELL_SHIFT];
        let vertex = chunk.xy.len() as u32;
        chunk.xy.push(p);
        chunk.keep.push(KeepZoom(0));
        chunk.pieces.push(PieceDesc {
            cell: cell_node(cell).hilbert() as u32,
            local,
            part,
            offset: 0,
            vertex,
            count: 1,
            left: 0,
            right: 0,
            class,
            flags: PieceDesc::WHOLE,
            bbox: piece_bbox(cell, &[p]),
        });
        chunk.parts.push(PartDesc {
            size: 0.0,
            polygon: part,
            keep: KeepZoom(0),
            role: PartRole::Point as u8,
            _0: 0,
        });
    }
    let pieces = &mut chunk.pieces[first_piece..];
    if pieces.iter().all(|p| p.cell == pieces[0].cell) {
        pieces.iter_mut().for_each(|p| p.flags |= PieceDesc::LOCAL);
    }
    let parts = chunk.parts.len() as u32 - first_part;
    let counts = &mut chunk.counts;
    counts[Counter::FeaturesMapped] += 1;
    counts[Counter::PartsMapped] += u64::from(parts);
    counts[Counter::PiecesMapped] += u64::from(parts);
    counts[Counter::VerticesMapped] += u64::from(parts);
    counts[Counter::VerticesStored] += u64::from(parts);
    chunk.features.push(FeatDesc {
        id: [id.0 as u64, (id.0 >> 64) as u64],
        tiebreak: tiebreak(xy[0]),
        fact,
        local,
        part: first_part,
        parts,
        range: 0,
        ranges: 0,
        source_part: 0,
        class,
        _0: 0,
        piece: 0,
    });
}

impl LineState<'_> {
    // One record per piece of each source part of at least 2 vertices, all sharing the row.
    fn feature(
        &mut self,
        wkb: &Wkb,
        scratch: &mut JoinScratch,
        pieces: &mut JoinPieces,
        id: GersId,
        class: u16,
        join_level: u8,
    ) {
        let c = &mut self.chunk;
        let row = self.rows;
        let push = |c: &mut LineChunk, k: usize, xy: &[Pos], join: u32, cut: u32| {
            c.lines.push(LineRec {
                id: [id.0 as u64, (id.0 >> 64) as u64],
                start: c.xy.len() as u32,
                source_part: k as u32,
                row,
                join,
                class,
                _0: 0,
                cut,
            });
            c.xy.extend_from_slice(xy);
        };
        for k in 0..wkb.rings.len() {
            let xy = wkb.part(k);
            if xy.len() < 2 {
                continue;
            }
            c.counts[Counter::LinesRead] += 1;
            c.counts[Counter::LineVerticesIn] += xy.len() as u64;
            if let Some(join) = cut_at_joins(xy, join_level, scratch, pieces) {
                push(c, k, xy, join, NO_CUT);
                continue;
            }
            let n = pieces.pieces.len();
            if n > 1 {
                c.counts[Counter::LinesCut] += 1;
                c.counts[Counter::LineCuts] += n as u64 - 1;
            }
            for (piece, p) in (0u32..).zip(&pieces.pieces) {
                let cut = if n == 1 {
                    NO_CUT
                } else {
                    c.cuts.push(LineCut {
                        window: p.window,
                        piece,
                        _0: 0,
                    });
                    c.cuts.len() as u32 - 1
                };
                push(c, k, &pieces.xy[p.vertices.clone()], p.join, cut);
            }
        }
        c.counts[Counter::VerticesRead] += wkb.coords;
        self.rows += 1;
    }
}

#[derive(Default)]
pub(crate) struct JoinScratch {
    crossings: Vec<(f64, Pos)>,
    owners: Vec<Option<u32>>,
    lengths: Vec<f64>,
}

// A part cut into pieces: its vertices with the cut vertices inserted, and per piece its vertices, owning cell and window.
#[derive(Default)]
pub(crate) struct JoinPieces {
    xy: Vec<Pos>,
    pieces: Vec<JoinPiece>,
}

struct JoinPiece {
    vertices: std::ops::Range<usize>,
    join: u32,
    window: [f64; 2],
}

// The `level` cell holding a part in one cell; else None, and `out` holds its runs owned by one cell each.
fn cut_at_joins(
    xy: &[Pos],
    level: u8,
    scratch: &mut JoinScratch,
    out: &mut JoinPieces,
) -> Option<u32> {
    let cell = |p: Pos| Node::at(level, p.into()).hilbert() as u32;
    let (lo, hi) = xy.iter().fold(([u32::MAX; 2], [0; 2]), |(lo, hi), p| {
        (
            [lo[0].min(p[0]), lo[1].min(p[1])],
            [hi[0].max(p[0]), hi[1].max(p[1])],
        )
    });
    if Node::at(level, lo.into()) == Node::at(level, hi.into()) {
        return Some(cell(lo));
    }
    let side = GRID_STEPS >> level;
    let JoinScratch {
        crossings,
        owners,
        lengths,
    } = scratch;
    out.xy.clear();
    out.pieces.clear();
    out.xy.push(xy[0]);
    for w in xy.windows(2) {
        let (a, b) = (w[0], w[1]);
        crossings.clear();
        for axis in 0..2 {
            let other = 1 - axis;
            let (from, to) = (a[axis].min(b[axis]), a[axis].max(b[axis]));
            let along = f64::from(b[axis]) - f64::from(a[axis]);
            let across = f64::from(b[other]) - f64::from(a[other]);
            let mut border = (from / side + 1) * side;
            while border < to {
                let t = (f64::from(border) - f64::from(a[axis])) / along;
                let mut p = [0; 2];
                p[axis] = border;
                p[other] = (f64::from(a[other]) + t * across).round_ties_even() as u32;
                crossings.push((t, p));
                border += side;
            }
        }
        crossings.sort_by(|x, y| x.0.total_cmp(&y.0));
        for &(_, p) in crossings.iter() {
            if out.xy.last() != Some(&p) && p != b {
                out.xy.push(p);
            }
        }
        out.xy.push(b);
    }
    owners.clear();
    owners.extend(out.xy.windows(2).map(|w| {
        let (p, q) = (w[0], w[1]);
        (p != q).then(|| cell([(p[0] + q[0]) / 2, (p[1] + q[1]) / 2]))
    }));
    let mut owner = owners.iter().flatten().copied().next()?;
    let mut start = 0;
    for i in 0..=owners.len() {
        let next = owners.get(i).map(|o| o.unwrap_or(owner));
        if next != Some(owner) {
            out.pieces.push(JoinPiece {
                vertices: start..i + 1,
                join: owner,
                window: [0.0; 2],
            });
            start = i;
        }
        if let Some(o) = next {
            owner = o;
        }
    }
    let mut at = 0.0;
    for p in &mut out.pieces {
        strokes::weighted_lengths(&out.xy[p.vertices.clone()], lengths);
        let from = at;
        at += lengths.iter().sum::<f64>();
        p.window = [from, at];
    }
    for p in &mut out.pieces {
        p.window = p.window.map(|m| m / at);
    }
    None
}

// Rings cleaned in place and grouped by polygon (a polygon without its outer ring is dropped); false when none is left.
pub(crate) fn clean(wkb: &mut Wkb, rings: &mut Vec<Ring>, polygons: &mut Vec<Polygon>) -> bool {
    rings.clear();
    polygons.clear();
    let mut ring = 0;
    for &polygon_end in &wkb.polygons {
        let first = rings.len();
        let (mut lo, mut hi) = ([u32::MAX; 2], [0; 2]);
        for r in ring..polygon_end as usize {
            let start = if r == 0 { 0 } else { wkb.rings[r - 1] };
            let outer = r == ring;
            let xy = &mut wkb.xy[start as usize..wkb.rings[r] as usize];
            let Some((n, size, rlo, rhi)) = clean_ring(xy, outer) else {
                if outer {
                    break;
                }
                continue;
            };
            lo = [lo[0].min(rlo[0]), lo[1].min(rlo[1])];
            hi = [hi[0].max(rhi[0]), hi[1].max(rhi[1])];
            rings.push(Ring {
                start,
                end: start + n as u32,
                outer,
                size,
            });
        }
        ring = polygon_end as usize;
        if rings.len() > first {
            polygons.push(Polygon {
                rings: first..rings.len(),
                lo,
                hi,
            });
        }
    }
    !rings.is_empty()
}

// Unclosed, outer rings clockwise in y-down: length, planar size and extent; None under 3 distinct vertices.
fn clean_ring(xy: &mut [Pos], outer: bool) -> Option<(usize, f64, Pos, Pos)> {
    let mut n = xy.len();
    while n > 1 && xy[n - 1] == xy[0] {
        n -= 1;
    }
    let ring = &mut xy[..n];
    let first = *ring.first()?;
    let second = *ring.iter().find(|&&v| v != first)?;
    ring.iter().find(|&&v| v != first && v != second)?;
    let (lo, hi) = ring.iter().fold(([u32::MAX; 2], [0; 2]), |(lo, hi), p| {
        (
            [lo[0].min(p[0]), lo[1].min(p[1])],
            [hi[0].max(p[0]), hi[1].max(p[1])],
        )
    });
    let area2 = if hi[0] - lo[0] < 1 << 16 && hi[1] - lo[1] < 1 << 16 && n < 1 << 30 {
        i128::from(shoelace::<i64>(ring))
    } else {
        shoelace::<i128>(ring)
    };
    if area2 != 0 && (area2 > 0) != outer {
        ring[1..].reverse();
    }
    let size = area2.unsigned_abs() as f64 * f64::from(1u32 << (2 * GRID_SHIFT - 1));
    Some((n, size, lo, hi))
}

// Twice the signed shoelace area in grid steps^2, exact while T holds every term.
fn shoelace<T>(ring: &[Pos]) -> T
where
    T: Copy + Default + From<u32> + Add<Output = T> + Sub<Output = T> + Mul<Output = T>,
{
    let o = ring[0];
    let rel = |p: &Pos| (T::from(p[0]) - T::from(o[0]), T::from(p[1]) - T::from(o[1]));
    ring.iter()
        .zip(ring.iter().cycle().skip(1))
        .fold(T::default(), |sum, (a, b)| {
            let ((x0, y0), (x1, y1)) = (rel(a), rel(b));
            sum + (x0 * y1 - x1 * y0)
        })
}

// Flat area times cos^2(lat) at mid Mercator y psi0: d ln(cos^2)/dpsi = -2 tanh psi, so |ln error| <= dpsi * tanh|psi|max <= dpsi * min(1, |psi|max).
pub(crate) fn polygon_area(xy: &[Pos], rings: &[Ring], polygon: &Polygon) -> f64 {
    let psi = |y: u32| PI * (1.0 - f64::from(y) / f64::from(1u32 << (31 - GRID_SHIFT)));
    let (north, south) = (psi(polygon.lo[1]), psi(polygon.hi[1]));
    let sign = |r: &Ring| if r.outer { 1.0 } else { -1.0 };
    if (north - south) * north.abs().max(south.abs()).min(1.0) <= AREA_LOG_ERROR {
        let flat: f64 = rings.iter().map(|r| sign(r) * r.size).sum();
        let c = math::cosh((north + south) / 2.0);
        return flat * (M_PER_UNIT * M_PER_UNIT) / (c * c);
    }
    rings
        .iter()
        .map(|r| sign(r) * ring_area_m2(&xy[r.start as usize..r.end as usize]))
        .sum()
}

// Geodesic area of a ring by spherical excess, summed over the edge-to-equator trapezoids.
fn ring_area_m2(xy: &[Pos]) -> f64 {
    let ll = |p: Pos| {
        let (lon, lat) = unproject(p.into());
        (lon.to_radians(), math::tan(lat.to_radians() / 2.0))
    };
    let first = ll(xy[0]);
    let mut prev = first;
    let mut excess = 0.0;
    for i in 0..xy.len() {
        let next = xy.get(i + 1).map_or(first, |&p| ll(p));
        let ((l1, t1), (l2, t2)) = (prev, next);
        let mut d = l2 - l1;
        if d > PI {
            d -= TAU;
        } else if d < -PI {
            d += TAU;
        }
        excess += 2.0 * math::atan2(math::tan(d / 2.0) * (t1 + t2), 1.0 + t1 * t2);
        prev = next;
    }
    excess.abs() * EARTH_RADIUS_M * EARTH_RADIUS_M
}

fn cell_node([x, y]: [u32; 2]) -> Node {
    Node {
        z: BASE_LEVEL,
        x,
        y,
    }
}

fn piece_bbox([x, y]: [u32; 2], xy: &[Pos]) -> [i16; 4] {
    let centre = |c: u32| (i64::from(c) << CELL_SHIFT) + (1 << (CELL_SHIFT - 1));
    let (cx, cy) = (centre(x), centre(y));
    let (lo, hi) = xy.iter().fold(([u32::MAX; 2], [0; 2]), |(lo, hi), p| {
        (
            [lo[0].min(p[0]), lo[1].min(p[1])],
            [hi[0].max(p[0]), hi[1].max(p[1])],
        )
    });
    let unit = CELL_SHIFT - 14;
    let down = |v: u32, c: i64| (i64::from(v) - c) >> unit;
    let up = |v: u32, c: i64| (i64::from(v) - c + (1 << unit) - 1) >> unit;
    [
        down(lo[0], cx),
        down(lo[1], cy),
        up(hi[0], cx),
        up(hi[1], cy),
    ]
    .map(|v| v.clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i16)
}

// The (subtype, class) columns of a batch and their codes, resolved once per pair of dictionary keys.
struct Classes<'a> {
    subtype: Option<Dict<'a>>,
    class: Option<Dict<'a>>,
    width: usize,
    filter: Option<&'a ClassFilter>,
}

struct Dict<'a> {
    keys: &'a DictionaryArray<Int32Type>,
    values: &'a StringArray,
}

impl<'a> Dict<'a> {
    fn new(column: Option<&'a ArrayRef>) -> Option<Option<Dict<'a>>> {
        let Some(column) = column else {
            return Some(None);
        };
        let keys = column.as_dictionary_opt::<Int32Type>()?;
        let values = keys.values().as_string_opt::<i32>()?;
        Some(Some(Dict { keys, values }))
    }

    // 0 for null, key + 1 otherwise.
    #[inline]
    fn slot(&self, row: usize) -> usize {
        if self.keys.is_null(row) {
            return 0;
        }
        let key = self.keys.keys().value(row) as usize;
        if self.values.is_null(key) { 0 } else { key + 1 }
    }

    fn value(&self, slot: usize) -> Option<&'a [u8]> {
        (slot > 0).then(|| self.values.value(slot - 1).as_bytes())
    }
}

impl<'a> Classes<'a> {
    // Clears `table` and `kept` unless `dicts` are this batch's dictionaries; None when a column is not a string dictionary.
    fn new(
        subtype: Option<&'a ArrayRef>,
        class: Option<&'a ArrayRef>,
        filter: Option<&'a ClassFilter>,
        table: &mut Vec<u16>,
        kept: &mut Vec<Option<bool>>,
        dicts: &mut Option<[Option<ArrayRef>; 2]>,
    ) -> Option<Classes<'a>> {
        let (subtype, class) = (Dict::new(subtype)?, Dict::new(class)?);
        let size = |d: &Option<Dict>| d.as_ref().map_or(1, |d| d.values.len() + 1);
        let width = size(&class);
        let now = [&subtype, &class].map(|d| d.as_ref().map(|d| Arc::clone(d.keys.values())));
        let same = dicts.as_ref().is_some_and(|was| {
            was.iter().zip(&now).all(|pair| match pair {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (a, b) => a.is_none() && b.is_none(),
            })
        });
        if !same {
            table.clear();
            table.resize(size(&subtype) * width, u16::MAX);
            kept.clear();
            if filter.is_some() {
                kept.resize(table.len(), None);
            }
            *dicts = Some(now);
        }
        Some(Classes {
            subtype,
            class,
            width,
            filter,
        })
    }

    // Whether the filter keeps the row's class key; evaluated once per key pair.
    #[inline]
    fn keeps(&self, row: usize, kept: &mut [Option<bool>]) -> bool {
        let Some(filter) = self.filter else {
            return true;
        };
        let slot = |d: &Option<Dict>| d.as_ref().map_or(0, |d| d.slot(row));
        let (s, c) = (slot(&self.subtype), slot(&self.class));
        *kept[s * self.width + c].get_or_insert_with(|| {
            let value = |d: &Option<Dict<'a>>, slot| d.as_ref().and_then(|d| d.value(slot));
            filter.keep(value(&self.class, c), value(&self.subtype, s))
        })
    }

    fn code(
        &self,
        row: usize,
        table: &mut [u16],
        dict: &mut crate::chunk::ClassDict,
    ) -> Option<u16> {
        let slot = |d: &Option<Dict>| d.as_ref().map_or(0, |d| d.slot(row));
        let (s, c) = (slot(&self.subtype), slot(&self.class));
        let code = &mut table[s * self.width + c];
        if *code == u16::MAX {
            let value = |d: &Option<Dict<'a>>, slot| d.as_ref().and_then(|d| d.value(slot));
            *code = dict.code([value(&self.subtype, s), value(&self.class, c)])?;
        }
        Some(*code)
    }
}
