use std::collections::HashMap;
use std::ops::Range;

use kiln_core::GridXY;
use kiln_geom::{RingGroups, Rings, Status, TriScratch, UnionScratch, triangulate, union};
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

// One feature's stored outline edge on a tile border with its inside in the tile: the border's
// `TileSquare::edge_lines` bit and its stretch along it, in tile units.
pub(crate) type Kept = (u8, u16, u16);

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

// Appends feature `f` of `rings` (tile units) as one volume: its rings turned and split where its roof
// triangles or its kept border stretches need a corner, each edge's wall from the real-edge rule, then
// its roof. False when neither the feature nor its union triangulates.
#[expect(clippy::too_many_arguments)]
pub(crate) fn volume(
    rings: &Rings,
    f: usize,
    h: Heights,
    kept: &[Kept],
    check: bool,
    s: &mut VolumeScratch,
    out: &mut VolumeLayer,
    stats: &mut RaisedStats,
) -> bool {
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

fn key(p: GridXY) -> u32 {
    p.x as u32 | (p.y as u32) << 16
}

// The roof of every polygon, indexes into `feature.xy`.
fn roof(feature: &Rings, tri: &mut TriScratch, out: &mut Vec<u32>) -> bool {
    out.clear();
    feature.polygons.iter().all(|p| {
        let rings = &feature.rings[p.start as usize..p.end as usize];
        triangulate(&feature.xy, rings, tri, out)
    })
}

// The next roof corner from `a` on the way to `b`: the end of the roof edge from `a` along a-b.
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

// An edge off the tile's border is a real outline edge; one along it is a tile cut unless a kept stretch
// of the feature on that border covers it.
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

// Feature `f` of `src` into `dst` as one feature: outer rings turned as triangles are and holes the other
// way, each edge along a border split at the ends of the kept stretches inside it.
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

// The ends of kept stretches strictly inside a-b when it lies along a border, in order from `a`.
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
