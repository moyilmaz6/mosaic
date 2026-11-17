use std::cell::RefCell;
use std::ops::Range;

use kiln_core::report::Counters;
use kiln_core::{FeatureRef, Frame, GeomKind, GersId, GridRect, GridXY, KeepZoom, Node};
use kiln_geom::{
    Chain, Lines, PiecesInRegion, RingGroups, Rings, clip_close, clip_lines, is_valid, snap,
    snap_lines, snap_xy,
};
use kiln_mlt::{AttrColumn, AttrValues, LayerColumns};
use kiln_store::{Batch, FeatureView, PartRole, Store};

use crate::assemble::{Entry, Joined, entries, join_part};
use crate::features::{OutFeature, OutValue, UnitFeatures};
use crate::functions::OutType;
use crate::order::{cmp_attrs, layer_order};
use crate::points::place;
use crate::read::{CellRead, clip_rect, complete_rect, read_unit, unit_frame};
use crate::rule::Source;
use crate::spans::{SpanField, SpanFrom, StrokePart, spans};
use crate::{LayerZoomRule, Scratch, merge};

#[derive(Clone, Debug, PartialEq)]
pub enum Unit {
    Empty,
    // Geometry is exactly the tile square.
    Fill(LayerColumns),
    Data(LayerColumns),
}

// One layer of one tile: select, assemble, clip, snap, merge or spans or label grid, order.
pub fn compute_unit(
    store: &Store,
    rule: &LayerZoomRule,
    tile: Node,
    scratch: &mut Scratch,
) -> (Unit, Counters) {
    WORK.with_borrow_mut(|w| {
        let mut counters = Counters::new();
        let at = w.gather(store, rule, tile, &mut scratch.batch, Mode::Compute);
        let feats = &mut w.feats;
        let empty_before = feats.features.len();
        match rule.kind {
            GeomKind::Polygon => {
                snap(&mut feats.rings, tile, at.frame, rule.extent);
                let rings = &feats.rings;
                feats
                    .features
                    .retain(|f| !rings.features[f.geom as usize].is_empty());
            }
            GeomKind::Line => {
                w.lines.clear();
                for f in &mut feats.features {
                    let (l0, f0) = (w.lines.lines.len() as u32, w.lines.features.len());
                    for r in feats.lines.features[f.geom as usize].clone() {
                        let r = &feats.lines.lines[r as usize];
                        clip_lines(
                            &feats.lines.xy[r.start as usize..r.end as usize],
                            at.square,
                            &mut w.lines,
                        );
                    }
                    w.lines.features.truncate(f0);
                    f.geom = f0 as u32;
                    w.lines.features.push(l0..w.lines.lines.len() as u32);
                }
                std::mem::swap(&mut feats.lines, &mut w.lines);
                snap_lines(&mut feats.lines, tile, at.frame, rule.extent);
                let lines = &feats.lines;
                feats
                    .features
                    .retain(|f| !lines.features[f.geom as usize].is_empty());
            }
            GeomKind::Point => {
                place(rule, at.frame, at.square, true, feats);
                snap_xy(&mut feats.points, tile, at.frame, rule.extent);
            }
        }
        let dropped = (empty_before - feats.features.len()) as u64;
        if dropped > 0 && rule.kind != GeomKind::Point {
            *counters.entry("dropped.empty_after_clip").or_default() += dropped;
        }
        let done = if rule.kind == GeomKind::Polygon {
            let order = |a: &OutFeature, b: &OutFeature| layer_order(rule, a, b);
            if rule.merge {
                merge::merge(&w.feats, order, &mut w.out, &mut counters);
            } else {
                merge::repair(&w.feats, &mut w.out, &mut counters);
            }
            &mut w.out
        } else {
            &mut w.feats
        };
        done.features.sort_by(|a, b| layer_order(rule, a, b));
        if done.features.is_empty() {
            return (Unit::Empty, counters);
        }
        let cols = columns(rule, done);
        let unit = if is_fill(done, tile, at, rule.extent) {
            Unit::Fill(cols)
        } else {
            Unit::Data(cols)
        };
        (unit, counters)
    })
}

// For kiln-check: a unit's geometry after clip and snap, before merge, spans or label grid.
#[derive(Clone, Debug)]
pub struct UnitInspect {
    pub kind: GeomKind,
    // Feature ids (stroke ids for lines), index-parallel with rings.features, lines.features or points.
    pub ids: Vec<GersId>,
    pub rings: Rings,
    pub lines: Lines,
    pub points: Vec<GridXY>,
    // Polygon layers: the groups handed to merge or repair.
    pub groups: RingGroups,
}

pub fn inspect_unit(
    store: &Store,
    rule: &LayerZoomRule,
    tile: Node,
    scratch: &mut Scratch,
    out: &mut UnitInspect,
) -> Counters {
    WORK.with_borrow_mut(|w| {
        let at = w.gather(store, rule, tile, &mut scratch.batch, Mode::Inspect);
        let feats = &mut w.feats;
        out.kind = rule.kind;
        out.rings.clear();
        out.lines.clear();
        out.points.clear();
        out.groups.clear();
        match rule.kind {
            GeomKind::Polygon => {
                snap(&mut feats.rings, tile, at.frame, rule.extent);
                out.rings.clone_from(&feats.rings);
                union_groups(rule, feats, &mut out.groups);
            }
            GeomKind::Line => {
                snap_xy(&mut feats.lines.xy, tile, at.frame, rule.extent);
                out.lines.clone_from(&feats.lines);
            }
            GeomKind::Point => {
                place(rule, at.frame, at.square, false, feats);
                snap_xy(&mut feats.points, tile, at.frame, rule.extent);
                out.points.clone_from(&feats.points);
            }
        }
        out.ids.clear();
        out.ids.extend(feats.features.iter().map(|f| f.id));
        Counters::new()
    })
}

thread_local! {
    static WORK: RefCell<Work> = RefCell::new(Work::default());
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    Inspect,
    Compute,
}

#[derive(Clone, Copy)]
struct At {
    frame: Frame,
    // The clip square in the unit frame.
    square: GridRect,
}

// One thread's buffers; nothing in them outlives a unit but capacity.
struct Work {
    reads: Vec<CellRead>,
    copies: Vec<i64>,
    entries: Vec<Entry>,
    joined: Joined,
    stored: Joined,
    region: PiecesInRegion,
    feats: UnitFeatures,
    out: UnitFeatures,
    lines: Lines,
}

impl Default for Work {
    fn default() -> Work {
        Work {
            reads: Vec::new(),
            copies: Vec::new(),
            entries: Vec::new(),
            joined: Joined::default(),
            stored: Joined::default(),
            region: PiecesInRegion::default(),
            feats: UnitFeatures::new(GeomKind::Polygon),
            out: UnitFeatures::new(GeomKind::Polygon),
            lines: Lines::default(),
        }
    }
}

impl Work {
    // The selected features of the unit, in the unit frame. Polygons: clipped and closed, one rings
    // feature each. Lines: clipped per stroke (Inspect) or unclipped spans (Compute). Points: every
    // present point read, unplaced. Nothing is snapped yet.
    fn gather(
        &mut self,
        store: &Store,
        rule: &LayerZoomRule,
        tile: Node,
        batch: &mut Batch,
        mode: Mode,
    ) -> At {
        let Work {
            reads,
            copies,
            entries: list,
            joined,
            stored,
            region,
            feats,
            ..
        } = self;
        read_unit(store, rule, tile, reads, batch, copies);
        entries(rule, batch, copies, list);
        let frame = unit_frame(tile);
        let at = At {
            frame,
            square: frame.rect(clip_rect(rule, tile)),
        };
        feats.clear(rule.kind);
        let (part_t, vertex_t) = (rule.part_t, rule.vertex_t);
        let tile_rect = frame.rect(tile.rect());
        if rule.kind == GeomKind::Polygon {
            region.complete = frame.rect(complete_rect(store, rule, tile));
        }
        for group in list.chunk_by(Entry::same_feature) {
            let ds = rule.select[usize::from(group[0].ds)].ds;
            let view = store.feature(ds, FeatureRef(group[0].feature));
            if rule.kind == GeomKind::Polygon && rings_apart(batch, &view, group, at.square) {
                continue;
            }
            let Some(base) = rule.evaluate(ds, &view) else {
                continue;
            };
            let present = |part: u32| {
                let row = view.part(part);
                row.keep.present(part_t)
                    && (row.polygon == part || view.part(row.polygon).keep.present(part_t))
            };
            match rule.kind {
                GeomKind::Polygon => {
                    region.clear();
                    joined.clear();
                    stored.clear();
                    for part in group.chunk_by(Entry::same_part) {
                        let copy = frame.world_copy(part[0].copy);
                        let in_tile = |e: &Entry| {
                            let node = if e.interior {
                                batch.interiors[e.at as usize].node
                            } else {
                                batch.cells[e.cell as usize].node
                            };
                            shares_area(copy.rect(node.rect()), tile_rect)
                        };
                        let p = part[0].part;
                        if !present(p) {
                            // A hole too small to show lies inside its polygon.
                            let polygon = view.part(p).polygon;
                            if polygon != p && present(polygon) {
                                region.held |= part.iter().any(in_tile);
                            }
                        } else if part[0].interior {
                            region.held |= part.iter().any(in_tile);
                        } else {
                            join_part(batch, part, true, vertex_t, joined);
                            join_part(batch, part, true, KeepZoom::MAX, stored);
                        }
                    }
                    for (is_stored, from) in [(false, &*joined), (true, &*stored)] {
                        for c in &from.chains {
                            let start = region.xy.len() as u32;
                            region.xy.extend(from.kept_xy(c));
                            let chain = Chain {
                                xy: start..region.xy.len() as u32,
                                closed: c.closed,
                            };
                            if is_stored {
                                region.stored.push(chain);
                            } else {
                                region.chains.push(chain);
                            }
                        }
                    }
                    if region.chains.is_empty() && !region.held {
                        continue;
                    }
                    clip_close(region, at.square, &mut feats.rings);
                    feats.features.push(OutFeature {
                        geom: feats.rings.features.len() as u32 - 1,
                        ..base
                    });
                }
                GeomKind::Line => {
                    joined.clear();
                    let parts = group.chunk_by(Entry::same_part);
                    for part in parts.filter(|p| !p[0].interior && present(p[0].part)) {
                        join_part(batch, part, false, vertex_t, joined);
                    }
                    if joined.chains.is_empty() {
                        continue;
                    }
                    if mode == Mode::Compute {
                        let fields = span_fields(rule, view.area_m2());
                        for c in &joined.chains {
                            let r = c.xy.start as usize..c.xy.end as usize;
                            let part = StrokePart {
                                feature: view,
                                xy: &joined.xy[r.clone()],
                                index: joined.index.get(r).unwrap_or(&[]),
                                kept: &joined.kept[c.kept.start as usize..c.kept.end as usize],
                            };
                            spans(&part, &fields, &base, feats);
                        }
                        continue;
                    }
                    let (l0, f0) = (feats.lines.lines.len() as u32, feats.lines.features.len());
                    let mut kept = Vec::new();
                    for c in &joined.chains {
                        kept.clear();
                        kept.extend(joined.kept_xy(c));
                        clip_lines(&kept, at.square, &mut feats.lines);
                    }
                    feats.lines.features.truncate(f0);
                    feats
                        .lines
                        .features
                        .push(l0..feats.lines.lines.len() as u32);
                    feats.features.push(OutFeature {
                        geom: f0 as u32,
                        ..base
                    });
                }
                GeomKind::Point => {
                    let parts = group.chunk_by(Entry::same_part);
                    let parts = parts.filter(|p| present(p[0].part));
                    for e in parts.flatten().filter(|e| !e.interior) {
                        let v = batch.pieces[e.at as usize].xy.start as usize;
                        if !batch.keep[v].present(vertex_t) {
                            continue;
                        }
                        feats.features.push(OutFeature {
                            geom: feats.points.len() as u32,
                            ..base.clone()
                        });
                        feats.points.push(batch.xy[v]);
                    }
                }
            }
        }
        at
    }
}

// Every piece is a whole outer ring whose bounding box shares no area with the square: the feature
// adds nothing to the unit, whatever its keeps (a hole would put the square inside its polygon).
fn rings_apart(batch: &Batch, view: &FeatureView<'_>, group: &[Entry], square: GridRect) -> bool {
    group.iter().all(|e| {
        if e.interior {
            return false;
        }
        let p = &batch.pieces[e.at as usize];
        if p.left != 0 || p.right != 0 || view.part(e.part).role != PartRole::Outer {
            return false;
        }
        let xy = &batch.xy[p.xy.start as usize..p.xy.end as usize];
        let (x0, x1) = xy
            .iter()
            .fold((i32::MAX, i32::MIN), |(a, b), v| (a.min(v.x), b.max(v.x)));
        let (y0, y1) = xy
            .iter()
            .fold((i32::MAX, i32::MIN), |(a, b), v| (a.min(v.y), b.max(v.y)));
        x1 <= square.min_x || x0 >= square.max_x || y1 <= square.min_y || y0 >= square.max_y
    })
}

fn shares_area(a: GridRect, b: GridRect) -> bool {
    a.min_x < b.max_x && b.min_x < a.max_x && a.min_y < b.max_y && b.min_y < a.max_y
}

// The tuple-borne output attributes of a line layer shown at this zoom.
fn span_fields(rule: &LayerZoomRule, area_m2: f64) -> Vec<SpanField> {
    rule.attrs
        .iter()
        .enumerate()
        .filter(|(_, a)| rule.attr_active(a, area_m2))
        .filter_map(|(out, a)| {
            let from = match &a.source {
                Source::Class => return None,
                Source::Path(p) => SpanFrom::Field(p.clone()),
                Source::Fn(f) => SpanFrom::Fn(f.tuple?),
            };
            Some(SpanField { out, from })
        })
        .collect()
}

// What merge or repair hands to the union: groups of more than one shape, and invalid single shapes.
fn union_groups(rule: &LayerZoomRule, feats: &UnitFeatures, out: &mut RingGroups) {
    let fs = &feats.features;
    let mut order: Vec<usize> = (0..fs.len())
        .filter(|&i| !feats.rings.features[fs[i].geom as usize].is_empty())
        .collect();
    order.sort_by(|&a, &b| {
        let attrs = if rule.merge {
            cmp_attrs(&fs[a].attrs, &fs[b].attrs)
        } else {
            a.cmp(&b)
        };
        attrs.then_with(|| layer_order(rule, &fs[a], &fs[b]))
    });
    let same = |a: &usize, b: &usize| rule.merge && cmp_attrs(&fs[*a].attrs, &fs[*b].attrs).is_eq();
    let mut one = Rings::default();
    for group in order.chunk_by(same) {
        if let &[f] = group {
            one.clear();
            copy_feature(&feats.rings, fs[f].geom, &mut one);
            if is_valid(&one) {
                continue;
            }
        }
        let start = out.rings.features.len() as u32;
        for &f in group {
            copy_feature(&feats.rings, fs[f].geom, &mut out.rings);
        }
        out.groups.push(start..out.rings.features.len() as u32);
    }
}

fn copy_feature(src: &Rings, f: u32, dst: &mut Rings) {
    let p0 = dst.polygons.len() as u32;
    for p in src.features[f as usize].clone() {
        let r0 = dst.rings.len() as u32;
        for r in src.polygons[p as usize].clone() {
            let xy = &src.rings[r as usize];
            let x0 = dst.xy.len() as u32;
            dst.xy
                .extend_from_slice(&src.xy[xy.start as usize..xy.end as usize]);
            dst.rings.push(x0..dst.xy.len() as u32);
        }
        dst.polygons.push(r0..dst.rings.len() as u32);
    }
    dst.features.push(p0..dst.polygons.len() as u32);
}

// One polygon feature whose only ring is the clip square.
fn is_fill(f: &UnitFeatures, tile: Node, at: At, extent: u32) -> bool {
    if f.kind != GeomKind::Polygon || f.features.len() != 1 {
        return false;
    }
    let polygons = &f.rings.features[f.features[0].geom as usize];
    if polygons.len() != 1 {
        return false;
    }
    let rings = &f.rings.polygons[polygons.start as usize];
    if rings.len() != 1 {
        return false;
    }
    let r = &f.rings.rings[rings.start as usize];
    let s = at.square;
    let mut corners = [
        GridXY {
            x: s.min_x,
            y: s.min_y,
        },
        GridXY {
            x: s.max_x,
            y: s.min_y,
        },
        GridXY {
            x: s.max_x,
            y: s.max_y,
        },
        GridXY {
            x: s.min_x,
            y: s.max_y,
        },
    ];
    snap_xy(&mut corners, tile, at.frame, extent);
    corners.sort_unstable();
    let mut ring = f.rings.xy[r.start as usize..r.end as usize].to_vec();
    ring.sort_unstable();
    ring == corners
}

fn columns(rule: &LayerZoomRule, f: &UnitFeatures) -> LayerColumns {
    let mut c = LayerColumns {
        name: rule.name.clone(),
        extent: rule.extent,
        kind: f.kind,
        geom_offsets: Vec::new(),
        part_offsets: Vec::new(),
        ring_offsets: Vec::new(),
        xy: Vec::new(),
        attrs: Vec::new(),
    };
    let xy = |c: &mut LayerColumns, src: &[GridXY], r: &Range<u32>| {
        c.xy.extend(
            src[r.start as usize..r.end as usize]
                .iter()
                .map(|p| [p.x, p.y]),
        );
    };
    match f.kind {
        GeomKind::Polygon => {
            let rings = &f.rings;
            c.geom_offsets.push(0);
            c.part_offsets.push(0);
            c.ring_offsets.push(0);
            for feat in &f.features {
                for p in rings.features[feat.geom as usize].clone() {
                    for r in rings.polygons[p as usize].clone() {
                        xy(&mut c, &rings.xy, &rings.rings[r as usize]);
                        c.ring_offsets.push(c.xy.len() as u32);
                    }
                    c.part_offsets.push(c.ring_offsets.len() as u32 - 1);
                }
                c.geom_offsets.push(c.part_offsets.len() as u32 - 1);
            }
        }
        GeomKind::Line => {
            let lines = &f.lines;
            c.geom_offsets.push(0);
            c.ring_offsets.push(0);
            for feat in &f.features {
                for l in lines.features[feat.geom as usize].clone() {
                    xy(&mut c, &lines.xy, &lines.lines[l as usize]);
                    c.ring_offsets.push(c.xy.len() as u32);
                }
                c.geom_offsets.push(c.ring_offsets.len() as u32 - 1);
            }
        }
        GeomKind::Point => {
            c.xy.extend(f.features.iter().map(|feat| {
                let p = f.points[feat.geom as usize];
                [p.x, p.y]
            }));
        }
    }
    for (i, a) in rule.attrs.iter().enumerate() {
        let values = f.features.iter().map(|feat| feat.attrs[i].as_ref());
        if values.clone().all(|v| v.is_none()) {
            continue;
        }
        let values = match a.ty {
            OutType::Bool => AttrValues::Bool(
                values
                    .map(|v| match v {
                        Some(OutValue::Bool(b)) => Some(*b),
                        _ => None,
                    })
                    .collect(),
            ),
            OutType::I64 => AttrValues::I64(
                values
                    .map(|v| match v {
                        Some(OutValue::I64(x)) => Some(*x),
                        _ => None,
                    })
                    .collect(),
            ),
            OutType::F64 => AttrValues::F64(
                values
                    .map(|v| match v {
                        Some(OutValue::F64(x)) => Some(*x),
                        _ => None,
                    })
                    .collect(),
            ),
            OutType::Str => AttrValues::Str(
                values
                    .map(|v| match v {
                        Some(OutValue::Str(s)) => Some(s.clone()),
                        _ => None,
                    })
                    .collect(),
            ),
        };
        c.attrs.push(AttrColumn {
            name: a.name.clone(),
            values,
        });
    }
    c
}
