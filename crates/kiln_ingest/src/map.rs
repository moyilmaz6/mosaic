use arrow_array::cast::AsArray;
use arrow_array::{Array, ArrayRef, BinaryViewArray, RecordBatch, StringViewArray};
use bytemuck::Zeroable;
use kiln_core::{
    Counter, Counts, DataType, DatasetId, GRID_STEPS, GeomKind, GersId, KeepZoom, Pos, Role,
    Simplify, project_pos, thread_cpu_s, tiebreak,
};
use kiln_geom::{holds_point, label_anchor};
use kiln_settings::{AttrKind, Limits};
use kiln_store::PartRole;
use rayon::prelude::*;

use crate::attrs::AttrPath;
use crate::chunk::{
    AttrColumn, Chunk, FeatDesc, LineChunk, LineCut, LineRec, NO_CUT, PartDesc, PieceDesc,
    RangedRec,
};
use crate::land::{self, LandScratch};
use crate::plan::{LineDataset, MappedDataset, PlannedFile};
use crate::source::Fetched;
use crate::wkb::Wkb;
use crate::{Clock, IngestCtx, IngestError, Result, attrs, tuple};

mod classes;
mod joins;
mod rings;
mod shape;

use classes::Classes;
use joins::{JoinPieces, JoinScratch, cut_at_joins};
use rings::Labeler;
pub(crate) use rings::{Polygon, Ring, clean, polygon_area};
use shape::{CELL_SHIFT, cell_node, piece_bbox, record_wide};
pub(crate) use shape::{Raw, Shaper, finish_pieces, keep_rule, shape_raw};

// Chunks per main dataset, in `rgs` order; `fetched` gives a row group's prefetched bytes.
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

// A chunk per main dataset (rings left in `raw` when asked), and its line records if any.
pub(crate) struct Mapped {
    pub chunks: Vec<Chunk>,
    pub raw: Raw,
    pub lines: Option<LineChunk>,
}

#[derive(Default)]
pub(crate) struct Scratch {
    pub wkb: Wkb,
    pub rings: Vec<Ring>,
    pub polygons: Vec<Polygon>,
    pub land: LandScratch,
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

struct Main<'a> {
    ds: &'a MappedDataset,
    chunk: Chunk,
}

// A row group's line records being mapped: columns of `attributes` and of whole-value range attributes, by line row.
pub(crate) struct LineState<'a> {
    ds: &'a LineDataset,
    pub chunk: LineChunk,
    pub attrs: Vec<AttrColumn>,
    whole: Vec<Option<AttrColumn>>,
    pub rows: u32,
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
        represent[ds.id.kind as usize] = file.open.file.ty != DataType::Division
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
        raw: raw.then(|| Raw {
            xy: Vec::with_capacity(vertices),
            ..Raw::default()
        }),
        line: file.line.as_ref().map(|ds| LineState::new(ds, rows)),
        s,
    };
    m.s.dicts = Default::default();
    let mut local = 0;
    for batch in file.open.read(rg, file.mask.clone(), fetched)? {
        let batch = batch
            .map_err(|e| IngestError::Data(format!("{}: {e}", file.open.file.location.name())))?;
        m.batch(&batch, local)?;
        local += batch.num_rows() as u32;
    }
    if let (Some(l), Some(p)) = (m.label, m.main(GeomKind::Polygon)) {
        let Main { ds, chunk: polygon } = &m.mains[p];
        let mut labelled = m.mains[l].chunk.features.iter().map(|f| f.local).peekable();
        let keep: Vec<u32> = (0u32..)
            .zip(&polygon.features)
            .filter_map(|(i, f)| labelled.next_if_eq(&f.local).map(|_| i))
            .collect();
        let kinds: Vec<AttrKind> = ds.attrs.iter().map(|a| a.kind).collect();
        let rows = polygon.features.len();
        let attrs = tuple::select_rows(&kinds, &polygon.attrs, rows, &keep);
        let classes = polygon.classes.clone();
        let label = &mut m.mains[l].chunk;
        (label.attrs, label.classes) = (attrs, classes);
    }
    let lines = m.line.map(|l| l.finish(m.s));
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

impl<'a> LineState<'a> {
    pub fn new(ds: &'a LineDataset, rows: usize) -> LineState<'a> {
        LineState {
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
        }
    }

    // The lines in `s.wkb` as the next line row.
    pub fn push(&mut self, s: &mut Scratch, id: GersId, class: u16, join_level: u8) {
        self.feature(&s.wkb, &mut s.join, &mut s.pieces, id, class, join_level);
    }

    pub fn finish(mut self, s: &mut Scratch) -> LineChunk {
        let scratch = &mut s.value;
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
    label: Option<usize>,
    extent: Option<[Pos; 2]>,
    represent: [bool; 3],
    raw: Option<Raw>,
    line: Option<LineState<'a>>,
    s: &'a mut Scratch,
}

impl Mapper<'_> {
    fn batch(&mut self, batch: &RecordBatch, local: u32) -> Result<()> {
        let column = |name: &str| {
            batch.column_by_name(name).ok_or_else(|| {
                let file = self.file.open.file.location.name();
                IngestError::Data(format!("{file}: no `{name}` column"))
            })
        };
        let bad = |name: &str| {
            let file = self.file.open.file.location.name();
            IngestError::Data(format!("{file}: `{name}` has an unexpected type"))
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
        let too_many = || IngestError::Data("more than 65535 classes in a row group".into());
        let primary = AttrPath::new("names.primary", AttrKind::String);
        let names = self
            .label
            .and_then(|_| attrs::descend(batch.column_by_name(&primary.root)?, &primary.tail));
        let named = |row: usize| {
            names.as_ref().is_some_and(|(leaf, valid)| {
                valid.as_ref().is_none_or(|v| v.is_valid(row)) && attrs::text(leaf, row).is_some()
            })
        };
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
                                _ => self.polygon_feature(m, local, id, class, named(row)),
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
        for main in self
            .mains
            .iter_mut()
            .filter(|m| m.ds.id.role == Role::Native)
        {
            let k = main.ds.id.kind as usize;
            let rows = &self.s.rows[k];
            let first = main.chunk.features.len() - rows.len();
            for (path, col) in main.ds.attrs.iter().zip(&mut main.chunk.attrs) {
                if path.is_read() {
                    attrs::gather(batch, path, rows, first, col);
                }
            }
            if let Some(countries) = &self.ctx.countries {
                let (paths, chunk) = (&main.ds.attrs, &mut main.chunk);
                let (cols, counts) = (&mut chunk.attrs, &mut chunk.counts);
                if file.open.file.ty == DataType::Division {
                    attrs::gather_hierarchy(batch, paths, rows, first, countries, cols, counts);
                } else {
                    let points = &self.s.points[k];
                    attrs::fill_country(points, first, countries, paths, cols, counts);
                }
            }
            if let Some(places) = &self.ctx.places {
                let (paths, chunk) = (&main.ds.attrs, &mut main.chunk);
                let (cols, counts) = (&mut chunk.attrs, &mut chunk.counts);
                attrs::gather_natural_earth(batch, paths, rows, first, places, cols, counts);
            }
        }
        if let Some(line) = self.line.as_mut() {
            let k = GeomKind::Line as usize;
            let rows = &self.s.rows[k];
            let first = line.rows as usize - rows.len();
            for (path, col) in line.ds.ds.attrs.iter().zip(&mut line.attrs) {
                if path.is_read() {
                    attrs::gather(batch, path, rows, first, col);
                }
            }
            if let Some(countries) = &self.ctx.countries {
                let (points, paths) = (&self.s.points[k], &line.ds.ds.attrs);
                let (cols, counts) = (&mut line.attrs, &mut line.chunk.counts);
                attrs::fill_country(points, first, countries, paths, cols, counts);
            }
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

    fn main(&self, kind: GeomKind) -> Option<usize> {
        self.mains
            .iter()
            .position(|m| m.ds.id == DatasetId::new(m.ds.id.ty, kind))
    }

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
        if let Some(m) = self.main(kind) {
            let main = &mut self.mains[m];
            let land = self.ctx.land.as_ref();
            if !land::keep(land, main.ds.on_land, self.s, &mut main.chunk.counts) {
                return Err(drop(Counter::DroppedOffLand));
            }
        }
        Ok((id, kind))
    }

    fn clean(&mut self) -> bool {
        let s = &mut *self.s;
        clean(&mut s.wkb, &mut s.rings, &mut s.polygons)
    }

    fn polygon_feature(&mut self, main: usize, local: u32, id: GersId, class: u16, named: bool) {
        let limits = &self.ctx.opts.settings.limits;
        let simplify = self.mains[main].ds.simplify;
        let (chunk, label) = match self.label.filter(|_| named) {
            Some(l) => {
                let [m, l] = self
                    .mains
                    .get_disjoint_mut([main, l])
                    .expect("the label main is another main");
                (&mut m.chunk, Some(&mut l.chunk))
            }
            None => (&mut self.mains[main].chunk, None),
        };
        let raw = self.raw.as_mut();
        let feature = Feature { local, id, class };
        polygon_feature(limits, simplify, chunk, self.s, raw, label, feature);
    }

    fn point_feature(&mut self, main: usize, local: u32, id: GersId, class: u16) {
        let chunk = &mut self.mains[main].chunk;
        push_points(chunk, &self.s.wkb.xy, local, id, class, 0.0);
        chunk.counts[Counter::VerticesRead] += self.s.wkb.coords;
    }
}

pub(crate) struct Feature {
    pub local: u32,
    pub id: GersId,
    pub class: u16,
}

// One feature into `chunk`, or left in `raw` when given; `label` gets its anchor.
pub(crate) fn polygon_feature(
    limits: &Limits,
    simplify: Simplify,
    chunk: &mut Chunk,
    s: &mut Scratch,
    mut raw: Option<&mut Raw>,
    label: Option<&mut Chunk>,
    feature: Feature,
) {
    let Feature { local, id, class } = feature;
    let rule = keep_rule(limits, simplify);
    let Scratch {
        wkb,
        rings: all,
        polygons,
        shape,
        label: labeler,
        ..
    } = s;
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
        let outer_part = chunk.parts.len() as u32 - first_part;
        for ring in rings {
            let part = chunk.parts.len() as u32 - first_part;
            let xy = &wkb.xy[ring.start as usize..ring.end as usize];
            let world_edge = match raw.as_deref_mut() {
                Some(raw) => {
                    raw.xy.extend_from_slice(xy);
                    raw.xy.push(xy[0]);
                    raw.ends.push(raw.xy.len() as u32);
                    false
                }
                None => shape.ring(chunk, rule, xy, &[], [local, part, u32::from(class)]),
            };
            chunk.parts.push(PartDesc {
                size: ring.size,
                polygon: outer_part,
                keep: if world_edge {
                    KeepZoom::MIN
                } else {
                    KeepZoom::from_area(ring.size, limits.size_floor_px)
                },
                role: if ring.outer {
                    PartRole::Outer
                } else {
                    PartRole::Inner
                } as u8,
                _0: 0,
            });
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
    if let Some(label) = label {
        let anchor = labeler.anchor(&wkb.xy, all, polygons);
        push_points(label, &[anchor], local, id, class, area.max(0.0));
    }
}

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
            corner: 0,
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
