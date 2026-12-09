use kiln_core::{Counter, Counts, GRID_SHIFT, GridRect, GridXY, Node};
use kiln_geom::TileGrid;
use kiln_store::BLOCK;
use tessera::{Layer, ModelLayer, ModelRow, SIZE_ONE, Tile};

use crate::BakeError;
use crate::attrs::{feature_id, part_gers};
use crate::clock::Phase;
use crate::labels::{LabelUnit, Offer, emit, on_tile};
use crate::rule::{EXTENT, LayerOut, Rule};
use crate::unit::{OutFeat, Probe, Unit, UnitScratch, scan_blocks, tile_frame};
use crate::window::{CellBox, WinCell, Window};

// A label layer's point candidates: each point of the tile, half-open, is one, its id the feature id of its GERS id.
pub(crate) fn unit(
    lu: LabelUnit<'_>,
    window: &Window<'_>,
    s: &mut UnitScratch,
    counts: &mut Counts,
    out: &mut Tile,
) -> Result<Unit, BakeError> {
    let LabelUnit { rule, tile, .. } = lu;
    if !find(rule, tile, window, s, counts) {
        return Ok(Unit::Empty);
    }
    s.clock.to(Phase::Points);
    let frame = tile_frame(tile);
    let grid = TileGrid::new(tile, frame, EXTENT);
    let UnitScratch {
        feats,
        points,
        cols,
        label,
        ..
    } = s;
    label.offers.clear();
    label.path.clear();
    for (i, (f, &at)) in (0u32..).zip(feats.iter().zip(points.iter())) {
        let shard = &rule.sources[usize::from(f.src)].shards[usize::from(f.shard)];
        label.offers.push(Offer {
            row: i,
            id: feature_id(part_gers(f.id, f.part)),
            at,
            on_tile: on_tile(grid.point(at)),
            path: 0..0,
            view: shard.views.get(f.row as usize).copied().unwrap_or(0),
        });
    }
    emit(lu, cols, label, counts, out)
}

pub(crate) fn models(
    rule: &Rule<'_>,
    layer: &LayerOut,
    tile: Node,
    window: &Window<'_>,
    s: &mut UnitScratch,
    counts: &mut Counts,
    out: &mut Tile,
) -> Result<Unit, BakeError> {
    if !find(rule, tile, window, s, counts) {
        return Ok(Unit::Empty);
    }
    s.clock.to(Phase::Points);
    let grid = TileGrid::new(tile, tile_frame(tile), EXTENT);
    let cols = &s.cols;
    let mut rows = Vec::with_capacity(s.feats.len());
    for (f, &at) in (0u32..).zip(&s.points) {
        if !cols.shown(f) {
            continue;
        }
        let text = cols.text(0, f);
        let Some(model) = text.and_then(|v| layer.classes.iter().position(|c| c.as_bytes() == v))
        else {
            return Err(BakeError::Class {
                tile,
                layer: layer.name.clone(),
                class: text.map(|v| String::from_utf8_lossy(v).into_owned()),
            });
        };
        let number = |c: usize| cols.get(c, f).map(f64::from_bits);
        let turn = turn_steps(number(1).unwrap_or(0.0));
        let size = (number(2).unwrap_or(1.0) * f64::from(SIZE_ONE)).round();
        if !(1.0..=255.0).contains(&size) {
            s.raised.clamped += 1;
        }
        let size = if size.is_nan() {
            SIZE_ONE
        } else {
            size.clamp(1.0, 255.0) as u16
        };
        let [x, y] = on_tile(grid.point(at)).map(|v| v as u16);
        rows.push(ModelRow {
            at: [x, y],
            turn,
            model: model as u32,
            size,
        });
    }
    if rows.is_empty() {
        return Ok(Unit::Empty);
    }
    rows.sort_unstable_by_key(|r| (r.model, r.at[1], r.at[0], r.turn, r.size));
    let n = rows.len() as u64;
    s.raised.rows += n;
    counts[Counter::PointsOut] += n;
    counts[Counter::FeaturesOut] += n;
    counts[Counter::VerticesOut] += n;
    out.layers.push(Layer::Models(ModelLayer {
        layer: rule.layer,
        rows,
    }));
    Ok(Unit::Data)
}

// Degrees clockwise from north in 1/65536 turns; not finite is 0.
pub(crate) fn turn_steps(degrees: f64) -> u16 {
    let t = degrees / 360.0;
    if t.is_finite() {
        (t.rem_euclid(1.0) * 65536.0).round() as u32 as u16
    } else {
        0
    }
}

fn find(
    rule: &Rule<'_>,
    tile: Node,
    window: &Window<'_>,
    s: &mut UnitScratch,
    counts: &mut Counts,
) -> bool {
    let r = tile.rect();
    let frame = tile_frame(tile);
    let side = 1i64 << (32 - GRID_SHIFT - u32::from(tile.z));
    let probe_square = GridRect {
        min_x: -1,
        min_y: -1,
        max_x: (side + 1) as i32,
        max_y: (side + 1) as i32,
    };
    let b = CellBox::of(r);
    s.feats.clear();
    s.saved.clear();
    s.points.clear();
    let mut tested = 0;
    for (si, src) in rule.sources.iter().enumerate() {
        let Some(dw) = window.dataset(src.ds) else {
            continue;
        };
        for y in b.y0..=b.y1 {
            for (_, wc) in dw.row(y, b.x0, b.x1) {
                let probe = Probe::at(frame, probe_square, wc.x, wc.y);
                tested += scan_cell(rule, si, wc, &probe, side, s, counts);
            }
        }
    }
    counts[Counter::PointsTested] += tested;
    counts[Counter::PointsMatched] += s.feats.len() as u64;
    if s.feats.is_empty() {
        return false;
    }
    s.clock.to(Phase::Attributes);
    s.fill(rule, counts);
    true
}

fn scan_cell(
    rule: &Rule<'_>,
    si: usize,
    wc: &WinCell<'_>,
    probe: &Probe,
    side: i64,
    s: &mut UnitScratch,
    counts: &mut Counts,
) -> u64 {
    let shard = &rule.sources[si].shards[usize::from(wc.shard)];
    let cell = &wc.view;
    let mut tested = 0;
    let (mut start, mut block) = (0usize, 0usize);
    for run in cell.runs {
        let (first, ordinary, end) = (start, run.ordinary as usize, run.end as usize);
        let blocks = block..block + (ordinary - first).div_ceil(BLOCK);
        (start, block) = (end, blocks.end);
        let Some(cut) = rule.run_cut(shard, run.class) else {
            counts[Counter::DropClassRuns] += 1;
            continue;
        };
        s.hits.clear();
        scan_blocks(
            cell,
            first..ordinary,
            blocks,
            probe,
            cut.part_t,
            &mut s.hits,
            counts,
        );
        for k in ordinary..end {
            if cell.piece_keep[k].present(cut.part_t) && probe.meets(cell.bbox[k]) {
                s.hits.push(k as u32);
            }
        }
        if s.hits.is_empty() {
            continue;
        }
        s.clock.to(Phase::Points);
        for &k in &s.hits {
            let p = &cell.pieces[k as usize];
            let v = p.vertex as usize;
            let [x, y] = cell.xy[v];
            let (qx, qy) = (i64::from(x) + probe.ox, i64::from(y) + probe.oy);
            if !((0..side).contains(&qx) && (0..side).contains(&qy))
                || !cell.keep[v].present(cut.vertex_t)
            {
                continue;
            }
            tested += 1;
            let Some((prog, saved)) =
                rule.select(shard, p.feature, &mut s.frame, Some(&mut s.saved), counts)
            else {
                continue;
            };
            let f = shard.view.feature(p.feature);
            s.feats.push(OutFeat {
                tiebreak: f.tiebreak,
                id: f.id().0,
                part: p.part,
                prog,
                saved,
                src: si as u8,
                shard: wc.shard,
                row: p.feature,
            });
            s.points.push(GridXY {
                x: qx as i32,
                y: qy as i32,
            });
        }
        s.clock.to(Phase::Find);
    }
    tested
}
