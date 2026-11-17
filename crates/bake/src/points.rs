use kiln_core::{Frame, GRID_SHIFT, GridRect, GridXY};

use crate::LayerZoomRule;
use crate::features::UnitFeatures;
use crate::order::layer_order;

// Keeps the points the half-open square holds and, with `grid`, only the first `limit` of each
// world-aligned label cell in layer order (ranked over the whole cell, also outside the square).
pub(crate) fn place(
    rule: &LayerZoomRule,
    frame: Frame,
    square: GridRect,
    grid: bool,
    feats: &mut UnitFeatures,
) {
    let point = |i: usize| feats.points[feats.features[i].geom as usize];
    let mut keep: Vec<bool> = (0..feats.features.len())
        .map(|i| holds(square, point(i)))
        .collect();
    if let Some(cells) = rule.label_grid.as_ref().filter(|_| grid) {
        let cell = |p: GridXY| {
            let at = |origin: i64, v: i32| {
                ((origin + (i64::from(v) << GRID_SHIFT)) as f64 / cells.size).floor() as i64
            };
            (at(frame.x, p.x), at(frame.y, p.y))
        };
        let mut order: Vec<usize> = (0..feats.features.len()).collect();
        order.sort_by(|&a, &b| {
            cell(point(a))
                .cmp(&cell(point(b)))
                .then_with(|| layer_order(rule, &feats.features[a], &feats.features[b]))
        });
        for group in order.chunk_by(|&a, &b| cell(point(a)) == cell(point(b))) {
            for &i in group.iter().skip(cells.limit as usize) {
                keep[i] = false;
            }
        }
    }
    let points = std::mem::take(&mut feats.points);
    let mut k = keep.iter();
    feats.features.retain(|_| *k.next().unwrap_or(&false));
    for f in &mut feats.features {
        let p = points[f.geom as usize];
        f.geom = feats.points.len() as u32;
        feats.points.push(p);
    }
}

fn holds(r: GridRect, p: GridXY) -> bool {
    r.min_x <= p.x && p.x < r.max_x && r.min_y <= p.y && p.y < r.max_y
}
