use kiln_core::{GridRect, GridXY};

use crate::clip::{ClipScratch, clip_cell};
use crate::{Chain, Chains, Rings};

#[derive(Default)]
pub struct CellScratch {
    feature: Chains,
    strip: Rings,
    strip_chains: Chains,
    clip: ClipScratch,
}

// Feature `f` of `rings` (tile units, 0..=extent) cut along a grid of `cells` x `cells`: one feature per cell it covers, appended.
pub fn cut_cells(
    rings: &Rings,
    f: usize,
    cells: u32,
    extent: i32,
    s: &mut CellScratch,
    out: &mut Rings,
) {
    let side = extent / cells.max(1) as i32;
    let Some(b) = bounds(rings, f) else {
        return;
    };
    let span = |lo: i32, hi: i32| (lo / side).max(0)..=((hi - 1) / side).min(cells as i32 - 1);
    let (columns, rows) = (span(b.min_x, b.max_x), span(b.min_y, b.max_y));
    if columns.start() == columns.end() && rows.start() == rows.end() {
        copy_feature(rings, f, out);
        return;
    }
    let CellScratch {
        feature,
        strip,
        strip_chains,
        clip,
    } = s;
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
        clip_cell(
            feature,
            column,
            tile,
            |st| {
                st.clone_from(feature);
                Some(grow(tile))
            },
            clip,
            strip,
        );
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
            clip_cell(
                strip_chains,
                cell,
                tile,
                |st| {
                    st.clone_from(strip_chains);
                    Some(grow(column))
                },
                clip,
                out,
            );
            if out.features.last().is_some_and(|p| p.is_empty()) {
                out.features.pop();
            }
        }
    }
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

fn grow(r: GridRect) -> GridRect {
    GridRect {
        min_x: r.min_x - 1,
        min_y: r.min_y - 1,
        max_x: r.max_x + 1,
        max_y: r.max_y + 1,
    }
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
