use std::collections::HashMap;
use std::ops::Range;

use kiln_core::GridXY;
use kiln_geom::{
    RingGroups, Rings, Status, TriScratch, UnionScratch, intersect, triangulate, union,
};
use tessera::{VolumeCorner, VolumeLayer};

use crate::rule::EXTENT;
use crate::task::RaisedStats;
use crate::unit::TILE_GRID;

const E: i32 = EXTENT as i32;

// A volume's class and heights, the same at every corner.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Heights {
    pub class: u16,
    pub base: u16,
    pub top: u16,
}

pub(crate) type Kept = (u8, u16, u16);

#[derive(Clone, Copy, Debug)]
pub(crate) struct VolumeRow {
    pub f: u32,
    pub h: Heights,
    pub yields: bool,
}

// One thread's buffers for cutting a footprint that yields; `rest` holds the last cut.
#[derive(Default)]
pub(crate) struct YieldScratch {
    whole: Rings,
    cover: Rings,
    points: Vec<GridXY>,
    old: Vec<GridXY>,
    stops: Vec<(i64, GridXY)>,
    pub rest: Rings,
    union: UnionScratch,
}

// One thread's buffers for writing volumes; nothing in them outlives a feature but capacity.
#[derive(Default)]
pub(crate) struct VolumeScratch {
    feature: Rings,
    groups: RingGroups,
    repaired: Rings,
    status: Vec<Status>,
    union: UnionScratch,
    tri: TriScratch,
    triangles: Vec<u32>,
    edges: Vec<(GridXY, GridXY)>,
    stops: Vec<GridXY>,
    corner_at: HashMap<u32, u32>,
}

pub(crate) struct VolumeFeature<'a> {
    pub rings: &'a Rings,
    pub f: usize,
    pub h: Heights,
    pub kept: &'a [Kept],
}

pub(crate) fn volume(
    feature: VolumeFeature<'_>,
    check: bool,
    s: &mut VolumeScratch,
    out: &mut VolumeLayer,
    stats: &mut RaisedStats,
) -> bool {
    let VolumeFeature { rings, f, h, kept } = feature;
    prepare(rings, f, kept, &mut s.feature, &mut s.stops);
    if !roof(&s.feature, &mut s.tri, &mut s.triangles) {
        s.groups.clear();
        copy(rings, f, &mut s.groups.rings);
        s.groups.groups.push(0..1);
        let us = &mut s.union;
        union(
            &s.groups,
            check,
            Some(TILE_GRID),
            us,
            &mut s.repaired,
            &mut s.status,
        );
        if s.status[0] == Status::Failed {
            return false;
        }
        prepare(&s.repaired, 0, kept, &mut s.feature, &mut s.stops);
        if !roof(&s.feature, &mut s.tri, &mut s.triangles) {
            return false;
        }
    }
    let VolumeScratch {
        feature,
        triangles,
        edges,
        corner_at,
        ..
    } = s;
    if feature.rings.is_empty() {
        return true;
    }
    let xy = &feature.xy;
    edges.clear();
    for t in triangles.as_chunks::<3>().0 {
        let p = t.map(|k| xy[k as usize]);
        edges.extend([(p[0], p[1]), (p[1], p[2]), (p[2], p[0])]);
    }
    edges.sort_unstable();
    corner_at.clear();
    let first = out.corners.len();
    let corner = |at: GridXY, wall: bool| VolumeCorner {
        at: [at.x as u16, at.y as u16],
        base: h.base,
        top: h.top,
        class: h.class,
        wall: u16::from(wall),
    };
    for r in &feature.rings {
        let ring = &xy[r.start as usize..r.end as usize];
        let start = out.corners.len();
        for (i, &a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            let mut at = a;
            loop {
                let next = along(edges, at, b).unwrap_or(b);
                let wall = real(at, next, kept);
                stats.walls += u64::from(wall);
                corner_at.entry(key(at)).or_insert(out.corners.len() as u32);
                out.corners.push(corner(at, wall));
                if next == b {
                    break;
                }
                at = next;
            }
        }
        let again = VolumeCorner {
            wall: 0,
            ..out.corners[start]
        };
        out.corners.push(again);
    }
    for &k in triangles.iter() {
        let at = xy[k as usize];
        let id = *corner_at.entry(key(at)).or_insert_with(|| {
            out.corners.push(corner(at, false));
            out.corners.len() as u32 - 1
        });
        out.indices.push(id);
    }
    stats.volumes += 1;
    stats.corners += (out.corners.len() - first) as u64;
    stats.triangles += (triangles.len() / 3) as u64;
    true
}

// Feature `f` less the features `over` of the same rings, as feature 0 of `s.rest`; outlines within `tol` off the tile border weld first, never adding ground.
pub(crate) fn remainder(
    rings: &Rings,
    f: usize,
    over: &[u32],
    check: bool,
    tol: i64,
    s: &mut YieldScratch,
) -> Status {
    s.whole.clear();
    copy(rings, f, &mut s.whole);
    let cover = &mut s.cover;
    cover.clear();
    cover
        .xy
        .extend([(0, 0), (E, 0), (E, E), (0, E)].map(|(x, y)| GridXY { x, y }));
    cover.rings.push(0..4);
    cover.polygons.push(0..1);
    cover.features.push(0..1);
    let (r0, x0) = (cover.rings.len(), cover.xy.len());
    for &c in over {
        copy(rings, c as usize, cover);
    }
    for r in &cover.rings[r0..] {
        cover.xy[span(r)].reverse();
    }
    if tol > 0 {
        let points = &mut s.points;
        points.clear();
        points.extend(s.whole.xy.iter().copied().filter(|&c| border(c) == 0));
        let own = points.len();
        points.extend(cover.xy[x0..].iter().copied().filter(|&c| border(c) == 0));
        points[own..].sort_unstable_by_key(|c| c.x);
        weld(
            &mut s.whole,
            0,
            &points[own..],
            tol,
            &mut s.old,
            &mut s.stops,
        );
        points.sort_unstable_by_key(|c| c.x);
        weld(cover, r0, points, tol, &mut s.old, &mut s.stops);
    }
    intersect(
        &s.whole,
        &s.cover,
        check,
        Some(TILE_GRID),
        &mut s.union,
        &mut s.rest,
    )
}

fn weld(
    r: &mut Rings,
    from: usize,
    points: &[GridXY],
    tol: i64,
    old: &mut Vec<GridXY>,
    stops: &mut Vec<(i64, GridXY)>,
) {
    let Some(base) = r.rings.get(from).map(|x| x.start) else {
        return;
    };
    old.clear();
    old.extend(r.xy.drain(base as usize..));
    for k in from..r.rings.len() {
        let ring = &old[(r.rings[k].start - base) as usize..(r.rings[k].end - base) as usize];
        let start = r.xy.len() as u32;
        for (i, &p) in ring.iter().enumerate() {
            let q = ring[(i + 1) % ring.len()];
            r.xy.push(p);
            let (dx, dy) = (i64::from(q.x - p.x), i64::from(q.y - p.y));
            let l2 = dx * dx + dy * dy;
            if l2 == 0 || border(p) & border(q) != 0 {
                continue;
            }
            stops.clear();
            let (lo, hi) = (i64::from(p.x.min(q.x)) - tol, i64::from(p.x.max(q.x)) + tol);
            let first = points.partition_point(|c| i64::from(c.x) < lo);
            for &c in points[first..].iter().take_while(|c| i64::from(c.x) <= hi) {
                if c == p || c == q {
                    continue;
                }
                let (cx, cy) = (i64::from(c.x - p.x), i64::from(c.y - p.y));
                let dot = cx * dx + cy * dy;
                let off = dx * cy - dy * cx;
                if 0 <= off && 0 < dot && dot < l2 && off * off <= tol * tol * l2 {
                    stops.push((dot, c));
                }
            }
            stops.sort_unstable_by_key(|&(dot, c)| (dot, c.x, c.y));
            stops.dedup_by_key(|s| s.1);
            r.xy.extend(stops.iter().map(|s| s.1));
        }
        r.rings[k] = start..r.xy.len() as u32;
    }
}

// The stretches of feature `f`'s ring edges that lie on a tile border.
pub(crate) fn border_spans(rings: &Rings, f: usize, out: &mut Vec<Kept>) {
    out.clear();
    for p in rings.features[f].clone() {
        for r in rings.polygons[p as usize].clone() {
            let ring = &rings.xy[span(&rings.rings[r as usize])];
            for (i, &a) in ring.iter().enumerate() {
                let b = ring[(i + 1) % ring.len()];
                let line = border(a) & border(b);
                if line == 0 {
                    continue;
                }
                let bit = line.isolate_lowest_one();
                let (u, v) = if bit & 3 != 0 { (a.y, b.y) } else { (a.x, b.x) };
                if u != v {
                    out.push((bit, u.min(v) as u16, u.max(v) as u16));
                }
            }
        }
    }
}

fn key(p: GridXY) -> u32 {
    p.x as u32 | (p.y as u32) << 16
}

fn roof(feature: &Rings, tri: &mut TriScratch, out: &mut Vec<u32>) -> bool {
    out.clear();
    feature.polygons.iter().all(|p| {
        let rings = &feature.rings[p.start as usize..p.end as usize];
        triangulate(&feature.xy, rings, tri, out)
    })
}

fn along(edges: &[(GridXY, GridXY)], a: GridXY, b: GridXY) -> Option<GridXY> {
    let from = edges.partition_point(|e| e.0 < a);
    let (dx, dy) = (i64::from(b.x - a.x), i64::from(b.y - a.y));
    edges[from..]
        .iter()
        .take_while(|e| e.0 == a)
        .map(|e| e.1)
        .find(|c| {
            let (cx, cy) = (i64::from(c.x - a.x), i64::from(c.y - a.y));
            dx * cy == dy * cx && dx * cx + dy * cy > 0 && cx * cx + cy * cy <= dx * dx + dy * dy
        })
}

// One bit per tile border through `p`, as `TileSquare::edge_lines`: left 1, right 2, top 4, bottom 8.
fn border(p: GridXY) -> u8 {
    u8::from(p.x == 0) | u8::from(p.x == E) << 1 | u8::from(p.y == 0) << 2 | u8::from(p.y == E) << 3
}

fn real(a: GridXY, b: GridXY, kept: &[Kept]) -> bool {
    let line = border(a) & border(b);
    if line == 0 {
        return true;
    }
    let bit = line.isolate_lowest_one();
    let (u, v) = if bit & 3 != 0 { (a.y, b.y) } else { (a.x, b.x) };
    let (lo, hi) = (u.min(v), u.max(v));
    kept.iter()
        .any(|&(k, l, h)| k == bit && i32::from(l) <= lo && hi <= i32::from(h))
}

fn prepare(src: &Rings, f: usize, kept: &[Kept], dst: &mut Rings, stops: &mut Vec<GridXY>) {
    dst.clear();
    for p in src.features[f].clone() {
        let r0 = dst.rings.len() as u32;
        for (k, r) in src.polygons[p as usize].clone().enumerate() {
            let ring = &src.xy[span(&src.rings[r as usize])];
            let turn = (area2(ring) > 0) != (k == 0);
            let x0 = dst.xy.len();
            for i in 0..ring.len() {
                let (a, b) = if turn {
                    (
                        ring[ring.len() - 1 - i],
                        ring[(2 * ring.len() - 2 - i) % ring.len()],
                    )
                } else {
                    (ring[i], ring[(i + 1) % ring.len()])
                };
                dst.xy.push(a);
                split(a, b, kept, stops);
                dst.xy.extend_from_slice(stops);
            }
            dst.rings.push(x0 as u32..dst.xy.len() as u32);
        }
        dst.polygons.push(r0..dst.rings.len() as u32);
    }
    dst.features.push(0..dst.polygons.len() as u32);
}

fn split(a: GridXY, b: GridXY, kept: &[Kept], stops: &mut Vec<GridXY>) {
    stops.clear();
    let line = border(a) & border(b);
    if line == 0 {
        return;
    }
    let bit = line.isolate_lowest_one();
    let vertical = bit & 3 != 0;
    let (u, v) = if vertical { (a.y, b.y) } else { (a.x, b.x) };
    let ends = kept
        .iter()
        .filter(|k| k.0 == bit)
        .flat_map(|k| [i32::from(k.1), i32::from(k.2)]);
    stops.extend(ends.filter(|&w| u.min(v) < w && w < u.max(v)).map(|w| {
        if vertical {
            GridXY { x: a.x, y: w }
        } else {
            GridXY { x: w, y: a.y }
        }
    }));
    stops.sort_unstable_by_key(|p| (i64::from(p.x - a.x)).abs() + (i64::from(p.y - a.y)).abs());
    stops.dedup();
}

fn area2(ring: &[GridXY]) -> i64 {
    (0..ring.len())
        .map(|i| {
            let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
            i64::from(p.x) * i64::from(q.y) - i64::from(q.x) * i64::from(p.y)
        })
        .sum()
}

fn span(r: &Range<u32>) -> Range<usize> {
    r.start as usize..r.end as usize
}

fn copy(src: &Rings, f: usize, dst: &mut Rings) {
    let p0 = dst.polygons.len() as u32;
    for p in src.features[f].clone() {
        let r0 = dst.rings.len() as u32;
        for r in src.polygons[p as usize].clone() {
            let x0 = dst.xy.len() as u32;
            dst.xy
                .extend_from_slice(&src.xy[span(&src.rings[r as usize])]);
            dst.rings.push(x0..dst.xy.len() as u32);
        }
        dst.polygons.push(r0..dst.rings.len() as u32);
    }
    dst.features.push(p0..dst.polygons.len() as u32);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_footprint_keeps_what_its_cutters_leave_and_their_courtyards() {
        // The yield cut must take each grounded volume's ground out of a footprint once, keep their courtyards, and hold at the tile border.
        let mut rings = Rings::default();
        let square = |x0: i32, y0: i32, x1: i32, y1: i32| {
            [(x0, y0), (x1, y0), (x1, y1), (x0, y1)].map(|(x, y)| GridXY { x, y })
        };
        let mut feature = |polygon: &[[GridXY; 4]]| {
            let (p, r0) = (rings.polygons.len() as u32, rings.rings.len() as u32);
            for (k, ring) in polygon.iter().enumerate() {
                let x0 = rings.xy.len() as u32;
                rings.xy.extend(ring);
                if k > 0 {
                    rings.xy[x0 as usize..].reverse();
                }
                rings.rings.push(x0..x0 + 4);
            }
            rings.polygons.push(r0..rings.rings.len() as u32);
            rings.features.push(p..p + 1);
        };
        feature(&[square(1000, 1000, 7000, 7000)]);
        feature(&[
            square(2000, 2000, 5000, 5000),
            square(3000, 3000, 4000, 4000),
        ]);
        feature(&[square(4000, 1500, 6000, 2500)]);
        feature(&[square(6000, 3000, E, 4000)]);
        let mut s = YieldScratch::default();
        let status = remainder(&rings, 0, &[1, 2, 3], true, 0, &mut s);
        assert!(matches!(status, Status::Done | Status::Moved), "{status:?}");
        let rest = &s.rest;
        assert_eq!(rest.features.len(), 1);
        let twice: i64 = rest.features[0]
            .clone()
            .flat_map(|p| rest.polygons[p as usize].clone())
            .map(|r| area2(&rest.xy[span(&rest.rings[r as usize])]))
            .sum();
        let (whole, courtyard) = (36_000_000, 1_000_000);
        let (first, second, overlap, border) =
            (9_000_000 - courtyard, 2_000_000, 500_000, 1_000_000);
        assert_eq!(twice, 2 * (whole - (first + second - overlap + border)));
    }
}
