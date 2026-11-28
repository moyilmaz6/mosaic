use kiln_core::{GridRect, GridXY};

use crate::clip::{ClipScratch, clip_cell};
use crate::{
    Chain, Chains, RingGroups, Rings, Status, UnionScratch, ValidScratch, feature_valid, union,
    winding_at,
};

#[derive(Default)]
pub struct CellScratch {
    feature: Chains,
    strip: Rings,
    strip_chains: Chains,
    clip: ClipScratch,
    groups: RingGroups,
    unioned: Rings,
    status: Vec<Status>,
    union: UnionScratch,
    valid: ValidScratch,
}

// Feature `f` of `rings` (tile units) cut along a `cells` x `cells` grid, one feature per covered cell appended; how many needed a union.
pub fn cut_cells(
    rings: &Rings,
    f: usize,
    cells: u32,
    extent: i32,
    s: &mut CellScratch,
    out: &mut Rings,
) -> Option<u32> {
    let side = extent / cells.max(1) as i32;
    let Some(b) = bounds(rings, f) else {
        return Some(0);
    };
    let span = |lo: i32, hi: i32| (lo / side).max(0)..=((hi - 1) / side).min(cells as i32 - 1);
    let (columns, rows) = (span(b.min_x, b.max_x), span(b.min_y, b.max_y));
    if columns.start() == columns.end() && rows.start() == rows.end() {
        copy_feature(rings, f, out);
        return Some(0);
    }
    let CellScratch {
        feature,
        strip,
        strip_chains,
        clip,
        groups,
        unioned,
        status,
        union: us,
        valid,
    } = s;
    let mut repaired = 0;
    chains_of(rings, f, feature);
    let tile = GridRect {
        min_x: 0,
        min_y: 0,
        max_x: extent,
        max_y: extent,
    };
    for i in columns {
        let column = GridRect {
            min_x: i * side,
            max_x: (i + 1) * side,
            ..tile
        };
        strip.clear();
        let w = winding_at(corner(column), segments(rings, f));
        let signed = clip_cell(feature, column, tile, w, clip, strip);
        if (signed || !valid_or_empty(strip, valid, &mut repaired))
            && !resolve(strip, tile, groups, us, unioned, status)
        {
            return None;
        }
        let Some(sb) = bounds(strip, 0) else {
            continue;
        };
        chains_of(strip, 0, strip_chains);
        for j in span(sb.min_y, sb.max_y) {
            let cell = GridRect {
                min_y: j * side,
                max_y: (j + 1) * side,
                ..column
            };
            let w = winding_at(corner(cell), segments(strip, 0));
            let signed = clip_cell(strip_chains, cell, tile, w, clip, out);
            if (signed || !valid_or_empty(out, valid, &mut repaired))
                && !resolve(out, tile, groups, us, unioned, status)
            {
                return None;
            }
            if out.features.last().is_some_and(|p| p.is_empty()) {
                out.features.pop();
            }
        }
    }
    Some(repaired)
}

fn valid_or_empty(rings: &Rings, s: &mut ValidScratch, repaired: &mut u32) -> bool {
    let f = rings.features.len() - 1;
    let ok = rings.features[f].is_empty() || feature_valid(rings, f, s);
    *repaired += u32::from(!ok);
    ok
}

fn corner(r: GridRect) -> GridXY {
    GridXY {
        x: r.min_x,
        y: r.min_y,
    }
}

fn segments(rings: &Rings, f: usize) -> impl Iterator<Item = (GridXY, GridXY)> + '_ {
    rings.features[f].clone().flat_map(move |p| {
        rings.polygons[p as usize].clone().flat_map(move |r| {
            let r = &rings.rings[r as usize];
            let xy = &rings.xy[r.start as usize..r.end as usize];
            (0..xy.len()).map(move |i| (xy[i], xy[(i + 1) % xy.len()]))
        })
    })
}

fn resolve(
    out: &mut Rings,
    tile: GridRect,
    groups: &mut RingGroups,
    us: &mut UnionScratch,
    unioned: &mut Rings,
    status: &mut Vec<Status>,
) -> bool {
    let f = out.features.len() - 1;
    groups.clear();
    copy_feature(out, f, &mut groups.rings);
    groups.groups.push(0..1);
    union(groups, false, Some(tile), us, unioned, status);
    let p0 = out.features[f].start as usize;
    let r0 = out
        .polygons
        .get(p0)
        .map_or(out.rings.len(), |p| p.start as usize);
    let x0 = out.rings.get(r0).map_or(out.xy.len(), |r| r.start as usize);
    out.features.truncate(f);
    out.polygons.truncate(p0);
    out.rings.truncate(r0);
    out.xy.truncate(x0);
    copy_feature(unioned, 0, out);
    status[0] != Status::Failed
}

fn bounds(rings: &Rings, f: usize) -> Option<GridRect> {
    let xy = rings.features.get(f)?.clone().flat_map(|p| {
        rings.polygons[p as usize].clone().flat_map(|r| {
            let r = &rings.rings[r as usize];
            &rings.xy[r.start as usize..r.end as usize]
        })
    });
    let (lo, hi) = xy.fold(
        (
            GridXY {
                x: i32::MAX,
                y: i32::MAX,
            },
            GridXY {
                x: i32::MIN,
                y: i32::MIN,
            },
        ),
        |(lo, hi), p| {
            (
                GridXY {
                    x: lo.x.min(p.x),
                    y: lo.y.min(p.y),
                },
                GridXY {
                    x: hi.x.max(p.x),
                    y: hi.y.max(p.y),
                },
            )
        },
    );
    (lo.x < hi.x && lo.y < hi.y).then_some(GridRect {
        min_x: lo.x,
        min_y: lo.y,
        max_x: hi.x,
        max_y: hi.y,
    })
}

fn chains_of(rings: &Rings, f: usize, out: &mut Chains) {
    out.clear();
    for p in rings.features[f].clone() {
        for r in rings.polygons[p as usize].clone() {
            let xy = &rings.rings[r as usize];
            let start = out.xy.len() as u32;
            out.xy
                .extend_from_slice(&rings.xy[xy.start as usize..xy.end as usize]);
            out.chains.push(Chain {
                xy: start..out.xy.len() as u32,
                closed: true,
            });
        }
    }
}

fn copy_feature(src: &Rings, f: usize, dst: &mut Rings) {
    let p0 = dst.polygons.len() as u32;
    for p in src.features[f].clone() {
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
