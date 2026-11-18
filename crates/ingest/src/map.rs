use std::f64::consts::{PI, TAU};
use std::ops::{Add, Mul, Sub};

use arrow_array::cast::AsArray;
use arrow_array::types::Int32Type;
use arrow_array::{
    Array, ArrayRef, BinaryViewArray, DictionaryArray, RecordBatch, StringArray, StringViewArray,
};
use kiln_core::{
    BASE_LEVEL, Counter, GRID_SHIFT, GRID_STEPS, GeomKind, GersId, KeepZoom, Node, Pos, WorldXY,
    thread_cpu_s, unproject,
};
use kiln_geom::{
    CutScratch, DpScratch, InteriorScratch, Part, cut, dp_keep, holds_cell, interior_nodes,
};
use kiln_store::PartRole;
use rayon::prelude::*;

use crate::chunk::{Chunk, FeatDesc, InteriorDesc, PartDesc, PieceDesc};
use crate::plan::PlannedFile;
use crate::wkb::Wkb;
use crate::{Clock, IngestCtx, IngestError, Result, attrs};

const EARTH_RADIUS_M: f64 = 6_371_008.8;
// Metres per world unit at the equator.
const M_PER_UNIT: f64 = TAU * EARTH_RADIUS_M / 4_294_967_296.0;
// ln(1 + 1e-4): the largest log scale error of the flat area that keeps it within 1e-4.
const AREA_LOG_ERROR: f64 = 9.999_500_033_330_834e-5;
// A z13 cell is 2^CELL_SHIFT steps wide.
const CELL_SHIFT: u32 = 32 - GRID_SHIFT - BASE_LEVEL as u32;

// The chunks of row groups `rgs` of one file, in that order, mapped in parallel.
pub(crate) fn map_row_groups(
    ctx: &IngestCtx,
    file: &PlannedFile,
    rgs: &[usize],
    clock: &Clock,
) -> Result<Vec<Chunk>> {
    rgs.par_iter()
        .map_init(Scratch::default, |s, &rg| {
            let cpu = thread_cpu_s();
            let chunk = map_row_group(ctx, file, rg, s);
            clock.mapped(thread_cpu_s() - cpu);
            chunk
        })
        .collect()
}

#[derive(Default)]
struct Scratch {
    wkb: Wkb,
    rings: Vec<Ring>,
    polygons: Vec<Polygon>,
    keep: Vec<KeepZoom>,
    xy: Vec<Pos>,
    index: Vec<u32>,
    stored_keep: Vec<KeepZoom>,
    polygon_xy: Vec<Pos>,
    polygon_ends: Vec<u32>,
    nodes: Vec<Node>,
    dp: DpScratch,
    cut: CutScratch,
    interior: InteriorScratch,
    rows: Vec<u32>,
    classes: Vec<u16>,
}

struct Ring {
    start: u32,
    end: u32,
    outer: bool,
    // Planar area in world units^2.
    size: f64,
}

struct Polygon {
    rings: std::ops::Range<usize>,
    lo: Pos,
    hi: Pos,
}

fn map_row_group(ctx: &IngestCtx, file: &PlannedFile, rg: usize, s: &mut Scratch) -> Result<Chunk> {
    let meta = &file.open.row_groups()[rg];
    let geometry_bytes = meta
        .columns()
        .iter()
        .find(|c| c.column_path().parts() == ["geometry"])
        .map_or(0, |c| c.uncompressed_size());
    let mut m = Mapper {
        ctx,
        file,
        chunk: Chunk::new(
            &file.dataset,
            meta.num_rows() as usize,
            geometry_bytes as usize / 16,
        ),
        store: KeepZoom::threshold(ctx.settings.limits.max_zoom, 1.0),
        s,
    };
    let mut local = 0;
    for batch in file.open.read(rg, file.mask.clone())? {
        let batch = batch
            .map_err(|e| IngestError::Source(format!("{}: {e}", file.open.file.location.name())))?;
        m.batch(&batch, local)?;
        local += batch.num_rows() as u32;
    }
    let mut chunk = m.chunk;
    chunk.counts[Counter::ChunkBytes] = chunk.bytes();
    Ok(chunk)
}

struct Mapper<'a> {
    ctx: &'a IngestCtx,
    file: &'a PlannedFile,
    chunk: Chunk,
    store: KeepZoom,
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
        let class = match &self.file.dataset.class_from {
            Some(p) => batch
                .column_by_name(&p.root)
                .and_then(|c| attrs::descend(c, &p.tail))
                .map(|(leaf, _)| leaf),
            None => batch.column_by_name("class"),
        };
        let classes = Classes::new(batch.column_by_name("subtype"), class, &mut self.s.classes)
            .ok_or_else(|| bad("subtype or class"))?;
        let first = self.chunk.features.len();
        self.s.rows.clear();
        for row in 0..batch.num_rows() {
            let drop = match self.feature(row, ids, geometry) {
                Ok(id) => {
                    let class = classes
                        .code(row, &mut self.s.classes, &mut self.chunk.classes)
                        .ok_or_else(|| {
                            IngestError::Source("more than 65535 classes in a row group".into())
                        })?;
                    match self.file.dataset.id.kind {
                        GeomKind::Point => self.point_feature(local + row as u32, id, class),
                        _ => self.polygon_feature(local + row as u32, id, class),
                    }
                    self.s.rows.push(row as u32);
                    None
                }
                Err(reason) => Some(reason),
            };
            self.chunk.counts[Counter::FeaturesRead] += 1;
            if let Some(reason) = drop {
                self.chunk.counts[reason] += 1;
            }
        }
        for (path, col) in self.file.dataset.attrs.iter().zip(&mut self.chunk.attrs) {
            attrs::gather(batch, path, &self.s.rows, first, col);
        }
        Ok(())
    }

    fn feature(
        &mut self,
        row: usize,
        ids: &StringViewArray,
        geometry: &BinaryViewArray,
    ) -> Result<GersId, Counter> {
        let id = ids
            .is_valid(row)
            .then(|| GersId::parse(ids.value(row).as_bytes()))
            .flatten()
            .ok_or(Counter::DroppedBadId)?;
        let wkb = geometry
            .is_valid(row)
            .then(|| geometry.value(row))
            .ok_or(Counter::DroppedBadGeometry)?;
        let want = self.file.dataset.id.kind;
        match Wkb::kind(wkb) {
            None => return Err(Counter::DroppedBadGeometry),
            Some(kind) if kind != want => return Err(Counter::DroppedOtherKind),
            Some(_) => {}
        }
        let kind = self.s.wkb.decode(wkb).ok_or(Counter::DroppedBadGeometry)?;
        if self
            .ctx
            .opts
            .bbox
            .is_some_and(|b| !self.s.wkb.intersects(&b))
        {
            return Err(Counter::DroppedOutsideExtent);
        }
        let kept = match kind {
            GeomKind::Point => !self.s.wkb.xy.is_empty(),
            _ => self.clean(),
        };
        if !kept {
            return Err(Counter::DroppedDegenerate);
        }
        Ok(id)
    }

    // Rings cleaned in place and grouped by polygon (a polygon without its outer ring is dropped); false when none is left.
    fn clean(&mut self) -> bool {
        let Scratch {
            wkb,
            rings,
            polygons,
            ..
        } = &mut *self.s;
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

    fn polygon_feature(&mut self, local: u32, id: GersId, class: u16) {
        let limits = &self.ctx.settings.limits;
        let store = self.store;
        let Mapper { chunk, s, .. } = self;
        let first_part = chunk.parts.len() as u32;
        let first_piece = chunk.pieces.len();
        let tiebreak = tiebreak(s.wkb.xy[s.rings[0].start as usize]);
        let mut area = 0.0;
        for polygon in &s.polygons {
            let rings = &s.rings[polygon.rings.clone()];
            area += polygon_area(&s.wkb.xy, rings, polygon);
            let interiors = holds_cell(polygon.lo, polygon.hi, BASE_LEVEL);
            s.polygon_xy.clear();
            s.polygon_ends.clear();
            let outer_part = chunk.parts.len() as u32 - first_part;
            for ring in rings {
                let part = chunk.parts.len() as u32 - first_part;
                let xy = &s.wkb.xy[ring.start as usize..ring.end as usize];
                s.keep.clear();
                dp_keep(
                    xy,
                    true,
                    &[],
                    limits.finest_tolerance_px,
                    store,
                    &mut s.dp,
                    &mut s.keep,
                );
                s.xy.clear();
                s.index.clear();
                s.stored_keep.clear();
                for ((i, &p), &k) in (0u32..).zip(xy).zip(&s.keep) {
                    if k.present(store) {
                        s.xy.push(p);
                        s.index.push(i);
                        s.stored_keep.push(k);
                    }
                }
                let counts = &mut chunk.counts;
                counts[Counter::VerticesStored] += s.xy.len() as u64;
                counts[Counter::VerticesNeverKept] += (xy.len() - s.xy.len()) as u64;
                cut(
                    Part {
                        xy: &s.xy,
                        index: &s.index,
                        keep: &s.stored_keep,
                        closed: true,
                    },
                    BASE_LEVEL,
                    &mut s.cut,
                    &mut chunk.xy,
                    &mut chunk.keep,
                );
                let pieces = &s.cut.pieces;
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
                        class,
                        flags,
                        bbox: piece_bbox(piece.cell, &chunk.xy[start..end]),
                    });
                }
                if interiors {
                    s.polygon_xy.extend_from_slice(&s.xy);
                    s.polygon_ends.push(s.polygon_xy.len() as u32);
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
            if interiors {
                s.nodes.clear();
                interior_nodes(
                    &s.polygon_xy,
                    &s.polygon_ends,
                    BASE_LEVEL,
                    &mut s.interior,
                    &mut s.nodes,
                );
                chunk.counts[Counter::InteriorNodes] += s.nodes.len() as u64;
                chunk.interiors.extend(s.nodes.iter().map(|n| InteriorDesc {
                    key: (n.hilbert() << (2 * (BASE_LEVEL - n.z)) << 8) | u64::from(n.z),
                    local,
                    part: outer_part,
                }));
            }
        }
        let pieces = &mut chunk.pieces[first_piece..];
        if pieces.iter().all(|p| p.cell == pieces[0].cell) {
            pieces.iter_mut().for_each(|p| p.flags |= PieceDesc::LOCAL);
        }
        let parts = chunk.parts.len() as u32 - first_part;
        let counts = &mut chunk.counts;
        counts[Counter::FeaturesMapped] += 1;
        counts[Counter::PartsMapped] += u64::from(parts);
        counts[Counter::PolygonsMapped] += s.polygons.len() as u64;
        counts[Counter::PiecesMapped] += pieces.len() as u64;
        counts[Counter::VerticesMapped] += pieces.iter().map(|p| u64::from(p.count)).sum::<u64>();
        counts[Counter::VerticesRead] += s.wkb.coords;
        chunk.features.push(FeatDesc {
            id: [id.0 as u64, (id.0 >> 64) as u64],
            tiebreak,
            fact: area.max(0.0),
            local,
            part: first_part,
            parts,
            range: 0,
            ranges: 0,
            class,
            flags: 0,
        });
    }

    // One part, piece and vertex per point, present from zoom 0; the east edge is stored as the west edge.
    fn point_feature(&mut self, local: u32, id: GersId, class: u16) {
        let Mapper { chunk, s, .. } = self;
        let first_part = chunk.parts.len() as u32;
        let first_piece = chunk.pieces.len();
        for (part, &[x, y]) in (0u32..).zip(&s.wkb.xy) {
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
        counts[Counter::VerticesRead] += s.wkb.coords;
        chunk.features.push(FeatDesc {
            id: [id.0 as u64, (id.0 >> 64) as u64],
            tiebreak: tiebreak(s.wkb.xy[0]),
            fact: 0.0,
            local,
            part: first_part,
            parts,
            range: 0,
            ranges: 0,
            class,
            flags: 0,
        });
    }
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
fn polygon_area(xy: &[Pos], rings: &[Ring], polygon: &Polygon) -> f64 {
    let psi = |y: u32| PI * (1.0 - f64::from(y) / f64::from(1u32 << (31 - GRID_SHIFT)));
    let (north, south) = (psi(polygon.lo[1]), psi(polygon.hi[1]));
    let sign = |r: &Ring| if r.outer { 1.0 } else { -1.0 };
    if (north - south) * north.abs().max(south.abs()).min(1.0) <= AREA_LOG_ERROR {
        let flat: f64 = rings.iter().map(|r| sign(r) * r.size).sum();
        let c = ((north + south) / 2.0).cosh();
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
        (lon.to_radians(), (lat.to_radians() / 2.0).tan())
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
        excess += 2.0 * ((d / 2.0).tan() * (t1 + t2)).atan2(1.0 + t1 * t2);
        prev = next;
    }
    excess.abs() * EARTH_RADIUS_M * EARTH_RADIUS_M
}

// 62-bit Hilbert index of a position, the east edge read as the west edge.
fn tiebreak(p: Pos) -> u64 {
    let p = WorldXY::from(p).wrapped();
    Node {
        z: 31,
        x: (p.x >> 1) as u32,
        y: p.y >> 1,
    }
    .hilbert()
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
    // Clears `table` for this batch; None when a column is not a string dictionary.
    fn new(
        subtype: Option<&'a ArrayRef>,
        class: Option<&'a ArrayRef>,
        table: &mut Vec<u16>,
    ) -> Option<Classes<'a>> {
        let (subtype, class) = (Dict::new(subtype)?, Dict::new(class)?);
        let size = |d: &Option<Dict>| d.as_ref().map_or(1, |d| d.values.len() + 1);
        let width = size(&class);
        table.clear();
        table.resize(size(&subtype) * width, u16::MAX);
        Some(Classes {
            subtype,
            class,
            width,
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
