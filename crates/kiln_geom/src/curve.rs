use std::ops::RangeInclusive;

use kiln_core::{GridRect, GridXY};

use crate::clip::{ClipScratch, clip_cell};
use crate::valid::area2;
use crate::{
    Chain, Chains, RingGroups, Rings, Status, TriScratch, UnionScratch, triangulate, union,
    winding_at,
};

#[derive(Default)]
pub struct CellScratch {
    feature: Chains,
    strip: Rings,
    strip_chains: Chains,
    clip: ClipScratch,
    pieces: Rings,
    repair: Repair,
}

#[derive(Default)]
struct Repair {
    groups: RingGroups,
    unioned: Rings,
    status: Vec<Status>,
    union: UnionScratch,
    tri: TriScratch,
    indexes: Vec<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeError {
    Union,
    Area { covered: i128, area: i128 },
}

// Feature `f` of `rings` (tile units) cut along a `cells` x `cells` grid and triangulated, three points per triangle appended to `out`; how many pieces needed a union.
pub fn shape_triangles(
    rings: &Rings,
    f: usize,
    cells: u32,
    extent: i32,
    s: &mut CellScratch,
    out: &mut Vec<GridXY>,
) -> Result<u32, ShapeError> {
    let cells = cells.max(1);
    let side = extent / cells as i32;
    let Some(b) = bounds(rings, f) else {
        return Ok(0);
    };
    let tile = GridRect {
        min_x: 0,
        min_y: 0,
        max_x: extent,
        max_y: extent,
    };
    let (columns, rows) = (
        span(b.min_x, b.max_x, side, cells),
        span(b.min_y, b.max_y, side, cells),
    );
    if cells == 1 || (columns.start() == columns.end() && rows.start() == rows.end()) {
        return s.repair.piece(rings, f, tile, out).map(u32::from);
    }
    if !cut_cells(rings, f, columns, side, cells, tile, s) {
        return Err(ShapeError::Union);
    }
    let CellScratch { pieces, repair, .. } = s;
    let mut repaired = 0;
    for g in 0..pieces.features.len() {
        repaired += u32::from(repair.piece(pieces, g, tile, out)?);
    }
    Ok(repaired)
}

fn span(lo: i32, hi: i32, side: i32, cells: u32) -> RangeInclusive<i32> {
    (lo / side).max(0)..=((hi - 1) / side).min(cells as i32 - 1)
}

fn cut_cells(
    rings: &Rings,
    f: usize,
    columns: RangeInclusive<i32>,
    side: i32,
    cells: u32,
    tile: GridRect,
    s: &mut CellScratch,
) -> bool {
    let CellScratch {
        feature,
        strip,
        strip_chains,
        clip,
        pieces,
        repair,
    } = s;
    pieces.clear();
    chains_of(rings, f, feature);
    for i in columns {
        let column = GridRect {
            min_x: i * side,
            max_x: (i + 1) * side,
            ..tile
        };
        strip.clear();
        let w = winding_at(corner(column), segments(rings, f));
        if clip_cell(feature, column, tile, w, clip, strip) && !repair.resolve(strip, tile) {
            return false;
        }
        let Some(sb) = bounds(strip, 0) else {
            continue;
        };
        chains_of(strip, 0, strip_chains);
        for j in span(sb.min_y, sb.max_y, side, cells) {
            let cell = GridRect {
                min_y: j * side,
                max_y: (j + 1) * side,
                ..column
            };
            let w = winding_at(corner(cell), segments(strip, 0));
            if clip_cell(strip_chains, cell, tile, w, clip, pieces) && !repair.resolve(pieces, tile)
            {
                return false;
            }
            if pieces.features.last().is_some_and(|p| p.is_empty()) {
                pieces.features.pop();
            }
        }
    }
    true
}

impl Repair {
    fn piece(
        &mut self,
        src: &Rings,
        g: usize,
        tile: GridRect,
        out: &mut Vec<GridXY>,
    ) -> Result<bool, ShapeError> {
        let repaired = !triangles(src, g, &mut self.tri, &mut self.indexes);
        if repaired
            && !(self.unite(src, g, tile)
                && triangles(&self.unioned, 0, &mut self.tri, &mut self.indexes))
        {
            return Err(ShapeError::Union);
        }
        let (src, g) = if repaired {
            (&self.unioned, 0)
        } else {
            (src, g)
        };
        let area = feature_area(src, g);
        let covered = self
            .indexes
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| area2(&t.map(|k| src.xy[k as usize])))
            .sum();
        if covered != area {
            return Err(ShapeError::Area { covered, area });
        }
        out.extend(self.indexes.iter().map(|&k| src.xy[k as usize]));
        Ok(repaired)
    }

    fn unite(&mut self, src: &Rings, f: usize, tile: GridRect) -> bool {
        self.groups.clear();
        copy_feature(src, f, &mut self.groups.rings);
        self.groups.groups.push(0..1);
        union(
            &self.groups,
            false,
            Some(tile),
            &mut self.union,
            &mut self.unioned,
            &mut self.status,
        );
        self.status[0] != Status::Failed
    }

    fn resolve(&mut self, out: &mut Rings, tile: GridRect) -> bool {
        let f = out.features.len() - 1;
        let done = self.unite(out, f, tile);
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
        copy_feature(&self.unioned, 0, out);
        done
    }
}

fn triangles(src: &Rings, g: usize, tri: &mut TriScratch, out: &mut Vec<u32>) -> bool {
    out.clear();
    src.features[g].clone().all(|p| {
        let rings = &src.polygons[p as usize];
        triangulate(
            &src.xy,
            &src.rings[rings.start as usize..rings.end as usize],
            tri,
            out,
        )
    })
}

fn feature_area(src: &Rings, g: usize) -> i128 {
    src.features[g]
        .clone()
        .flat_map(|p| src.polygons[p as usize].clone().enumerate())
        .map(|(k, r)| {
            let r = &src.rings[r as usize];
            let a = area2(&src.xy[r.start as usize..r.end as usize]).abs();
            if k == 0 { a } else { -a }
        })
        .sum()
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
