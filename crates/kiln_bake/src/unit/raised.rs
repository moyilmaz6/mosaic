use kiln_core::{Counter, Counts};
use kiln_geom::Status;
use tessera::{VolumeCorner, VolumeLayer};

use super::probe::Probe;
use super::{At, UnitScratch, WORLD, bounds, class_of};
use crate::BakeError;
use crate::attrs::Columns;
use crate::chain::{TilePart, tile_part};
use crate::clock::Phase;
use crate::rule::{LayerOut, Rule};
use crate::seams::OnEdge;
use crate::volume::{Heights, Kept, VolumeFeature, VolumeRow, border_spans, remainder, volume};
use crate::window::{CELL_SHIFT, CellBox, Window};

#[derive(Clone, Copy, Debug)]
pub(super) struct Border {
    pub(super) side: u8,
    pub(super) lo: u16,
    pub(super) hi: u16,
    pub(super) inward: bool,
    pub(super) key: u64,
    pub(super) role: Role,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Role {
    Other,
    Grounded,
    Yields,
}

// Each stretch's own record; a yielding volume's are left to `raise`, which knows what its cut keeps.
pub(super) fn border_records(layer: u16, borders: &[Border], on_edge: &mut Vec<OnEdge>) {
    on_edge.extend(
        borders
            .iter()
            .filter(|b| b.role != Role::Yields)
            .map(|b| OnEdge {
                side: b.side,
                layer,
                key: b.key,
                lo: b.lo,
                hi: b.hi,
                inward: b.inward,
            }),
    );
}

fn unkept(kept: &[Kept], side: u8, lo: u16, hi: u16, mut each: impl FnMut(u16, u16)) {
    let mut from = lo;
    for &(_, l, r) in kept.iter().filter(|k| k.0 == side && k.2 > lo && k.1 < hi) {
        if l > from {
            each(from, l);
        }
        from = from.max(r);
    }
    if from < hi {
        each(from, hi);
    }
}

pub(super) fn seam_key(h: Heights) -> u64 {
    VolumeCorner {
        class: h.class,
        base: h.base,
        top: h.top,
        ..VolumeCorner::default()
    }
    .seam_key()
}

pub(super) fn volumes(
    rule: &Rule<'_>,
    layer: &LayerOut,
    at: &At<'_>,
    s: &mut UnitScratch,
    counts: &mut Counts,
) -> Result<VolumeLayer, BakeError> {
    let UnitScratch {
        feats,
        order,
        cols,
        rows,
        raised,
        ..
    } = &mut *s;
    order.sort_unstable_by_key(|&f| {
        let o = &feats[f as usize];
        (o.id, o.src, o.shard, o.row)
    });
    rows.clear();
    for &f in order.iter() {
        let Some(class) = class_of(layer, cols, f) else {
            return Err(BakeError::Class {
                tile: at.tile,
                layer: layer.name.clone(),
                class: cols
                    .text(0, f)
                    .map(|v| String::from_utf8_lossy(v).into_owned()),
            });
        };
        let h = heights(cols, f, class, &mut raised.clamped);
        if h.base >= h.top {
            raised.dropped += 1;
            continue;
        }
        rows.push(VolumeRow {
            f,
            h,
            yields: yields(cols, f, rule.yields),
        });
    }
    raise(rule.layer, rule.check_union, rule.weld, s, counts).ok_or_else(|| at.union_failed())
}

// The volumes of `rows` in order, each that yields less the grounded volumes it meets; None when a union fails.
pub(super) fn raise(
    layer: u16,
    check: bool,
    weld: i64,
    s: &mut UnitScratch,
    counts: &mut Counts,
) -> Option<VolumeLayer> {
    let UnitScratch {
        out,
        walls,
        rows,
        ground,
        borders,
        spans,
        over,
        yielding,
        on_edge,
        clock,
        volume: scratch,
        raised,
        ..
    } = s;
    walls.sort_unstable();
    ground.clear();
    if rows.iter().any(|r| r.yields) {
        let grounded = rows.iter().filter(|r| !r.yields && r.h.base == 0);
        ground.extend(grounded.map(|r| (r.f, bounds(out, r.f as usize))));
    }
    let grounded = borders.iter().filter(|b| b.role == Role::Grounded);
    let mut volumes = VolumeLayer {
        layer,
        ..VolumeLayer::default()
    };
    let mut kept = Vec::new();
    for &VolumeRow { f, h, yields } in rows.iter() {
        let from = walls.partition_point(|w| w.0 < f);
        let to = walls.partition_point(|w| w.0 <= f);
        kept.clear();
        kept.extend(walls[from..to].iter().map(|w| (w.1, w.2, w.3)));
        let (mut rings, mut g) = (&*out, f as usize);
        if yields {
            let record = |side, lo, hi, inward| OnEdge {
                side,
                layer,
                key: seam_key(h),
                lo,
                hi,
                inward,
            };
            let own = kept.len();
            border_spans(out, g, spans);
            for c in grounded.clone() {
                for &(_, a, b) in spans.iter().filter(|e| e.0 == c.side) {
                    let (lo, hi) = (c.lo.max(a), c.hi.min(b));
                    if lo >= hi {
                        continue;
                    }
                    if !c.inward {
                        kept.push((c.side, lo, hi));
                    }
                    unkept(&kept[..own], c.side, lo, hi, |lo, hi| {
                        on_edge.push(record(c.side, lo, hi, !c.inward));
                    });
                }
            }
            let b = bounds(out, g);
            over.clear();
            over.extend(
                ground
                    .iter()
                    .filter(|(_, c)| b[0] < c[2] && c[0] < b[2] && b[1] < c[3] && c[1] < b[3])
                    .map(|&(c, _)| c),
            );
            if !over.is_empty() {
                raised.yielded += 1;
                clock.to(Phase::Union);
                let cut = remainder(out, g, over, check, weld, yielding);
                clock.to(Phase::Shapes);
                match cut {
                    Status::Failed => return None,
                    Status::Empty => {
                        raised.covered += 1;
                        continue;
                    }
                    Status::Done | Status::Moved => {
                        (rings, g) = (&yielding.rest, 0);
                        border_spans(rings, g, spans);
                    }
                }
            }
            for &(side, l, r) in &kept[..own] {
                for &(_, a, b) in spans.iter().filter(|e| e.0 == side) {
                    let (lo, hi) = (l.max(a), r.min(b));
                    if lo < hi {
                        on_edge.push(record(side, lo, hi, true));
                    }
                }
            }
        }
        let (corners, triangles) = (volumes.corners.len(), volumes.indices.len());
        if !volume(
            VolumeFeature {
                rings,
                f: g,
                h,
                kept: &kept,
            },
            check,
            scratch,
            &mut volumes,
            raised,
        ) {
            return None;
        }
        counts[Counter::FeaturesOut] += 1;
        counts[Counter::VerticesOut] += (volumes.corners.len() - corners) as u64;
        counts[Counter::TrianglesOut] += ((volumes.indices.len() - triangles) / 3) as u64;
    }
    Some(volumes)
}

pub(super) fn yields(cols: &Columns, f: u32, column: Option<usize>) -> bool {
    column.is_some_and(|c| cols.get(c, f) == Some(1))
}

// The rounded heights of a volume row: columns 1 and 2 hold its top and base in metres, null as 0.
pub(super) fn heights(cols: &Columns, f: u32, class: usize, clamped: &mut u64) -> Heights {
    let per_m = f64::from((1.0 / tessera::HEIGHT_STEP_M).round());
    let mut step = |c: usize| {
        let v = (cols.get(c, f).map_or(0.0, f64::from_bits) * per_m).round();
        if !(0.0..=f64::from(u16::MAX)).contains(&v) {
            *clamped += 1;
        }
        if v.is_nan() {
            0
        } else {
            v.clamp(0.0, f64::from(u16::MAX)) as u16
        }
    };
    let top = step(1);
    let base = step(2);
    Heights {
        class: class as u16,
        base,
        top,
    }
}

pub(super) fn walls_beyond(rule: &Rule<'_>, window: &Window<'_>, at: &At<'_>, s: &mut UnitScratch) {
    let r = at.tile.rect();
    let size = 1i64 << CELL_SHIFT;
    let home = CellBox::of(r);
    let east = r.max_x.rem_euclid(size) == 0;
    let south = r.max_y % size == 0 && r.max_y < WORLD;
    if !east && !south {
        return;
    }
    s.ids.clear();
    s.ids.extend(
        s.feats
            .iter()
            .enumerate()
            .map(|(w, f)| (f.src, f.id, w as u32)),
    );
    s.ids.sort_unstable();
    let rows = (home.y0..=home.y1)
        .filter(|_| east)
        .map(|y| (y, home.x1 + 1, home.x1 + 1))
        .chain(south.then_some((home.y1 + 1, home.x0, home.x1)));
    for (y, x0, x1) in rows {
        for (si, src) in rule.sources.iter().enumerate() {
            let Some(dw) = window.dataset(src.ds) else {
                continue;
            };
            for (_, wc) in dw.row(y, x0, x1) {
                let shard = &src.shards[usize::from(wc.shard)];
                let (view, cell) = (&shard.view, &wc.view);
                let probe = Probe::new(at, wc.x, wc.y);
                let wide = cell.runs.iter().flat_map(|run| {
                    let (ordinary, end) = (run.ordinary as usize, run.end as usize);
                    cell.pieces[ordinary..end]
                        .chunk_by(|a, b| a.feature == b.feature)
                        .scan(ordinary, |at, g| {
                            *at += g.len();
                            Some(*at - g.len()..*at)
                        })
                });
                for pieces in wide {
                    let row = cell.pieces[pieces.start].feature;
                    if view
                        .wide_box(row)
                        .is_some_and(|b| at.misses(b, (probe.ox, probe.oy)))
                    {
                        continue;
                    }
                    let id = view.feature(row).id().0;
                    let from = s.ids.partition_point(|e| (e.0, e.1) < (si as u8, id));
                    let Some(&(.., w)) = s.ids.get(from).filter(|e| (e.0, e.1) == (si as u8, id))
                    else {
                        continue;
                    };
                    let cut = rule.cut(shard, row);
                    let (parts, part_keep) = (view.parts(row), view.part_keep(row));
                    let present = |p: u32| {
                        let polygon = parts[p as usize].polygon;
                        part_keep[p as usize].present(cut.part_t)
                            && (polygon == p || part_keep[polygon as usize].present(cut.part_t))
                    };
                    for j in pieces.filter(|&j| present(cell.pieces[j].part)) {
                        s.part.on.clear();
                        s.beyond.clear();
                        tile_part(
                            TilePart {
                                n: 1,
                                piece: |_| probe.piece(cell, j),
                                ring: false,
                            },
                            &at.edge,
                            cut.vertex_t,
                            &mut s.part,
                            &mut s.beyond,
                            |_, _| {},
                        );
                        for &(bit, a, b, _) in s.part.on.iter().filter(|e| e.3) {
                            let (p, q) = (at.grid.shape_point(a), at.grid.shape_point(b));
                            let (u, v) = if bit & 3 != 0 { (p.y, q.y) } else { (p.x, q.x) };
                            if u != v {
                                s.walls.push((w, bit, u.min(v) as u16, u.max(v) as u16));
                            }
                        }
                    }
                }
            }
        }
    }
}
