use std::ops::Range;

use kiln_core::{BASE_LEVEL, Counter, Counts, GridXY, KeepZoom};
use kiln_geom::{clip_close, smooth, winding_step};
use kiln_store::{BLOCK, CellView, PartRole, PieceRow};

use super::probe::{Probe, copy_offset};
use super::rings::{Clipped, Common, common, finish};
use super::{At, Found, UnitScratch, WORLD};
use crate::BakeError;
use crate::chain::{TilePart, tile_part};
use crate::clock::Phase;
use crate::rule::{Cut, Rule, ShardRule};
use crate::window::{CELLS, CellBox, DatasetWindow, WinCell, Window};

struct ScanCell<'a, 's> {
    src: u8,
    shard: &'a ShardRule<'s>,
    wc: &'a WinCell<'s>,
    probe: Probe,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Gathered {
    src: u8,
    shard: u16,
    row: u32,
    interior: bool,
    part: u32,
    offset: u32,
    inside: bool,
    hilbert: u64,
    at: u32,
    piece: u32,
}

const _: () = assert!(BLOCK <= 64);

pub(super) fn scan_cell(
    rule: &Rule<'_>,
    si: usize,
    wi: usize,
    wc: &WinCell<'_>,
    at: &At<'_>,
    s: &mut UnitScratch,
    counts: &mut Counts,
) -> Result<(), BakeError> {
    let shard = &rule.sources[si].shards[usize::from(wc.shard)];
    let cell = &wc.view;
    let c = ScanCell {
        src: si as u8,
        shard,
        wc,
        probe: Probe::new(at, wc.x, wc.y),
    };
    let (mut start, mut block) = (0usize, 0usize);
    for run in cell.runs {
        let (first, ordinary, end) = (start, run.ordinary as usize, run.end as usize);
        let blocks = block..block + (ordinary - first).div_ceil(BLOCK);
        (start, block) = (end, blocks.end);
        let Some(cut) = rule.run_cut(shard, run.class) else {
            counts[Counter::DropClassRuns] += 1;
            continue;
        };
        let mut hits = std::mem::take(&mut s.hits);
        hits.clear();
        scan_blocks(
            cell,
            first..ordinary,
            blocks,
            &c.probe,
            cut.part_t,
            &mut hits,
            counts,
        );
        if !hits.is_empty() {
            s.clock.to(Phase::Polygons);
        }
        let mut done = first;
        for &h in &hits {
            let k = h as usize;
            if k < done {
                continue;
            }
            let row = cell.pieces[k].feature;
            let same = |p: &PieceRow| p.feature == row;
            let i = k - cell.pieces[first..k]
                .iter()
                .rev()
                .take_while(|p| same(p))
                .count();
            done = k
                + 1
                + cell.pieces[k + 1..ordinary]
                    .iter()
                    .take_while(|p| same(p))
                    .count();
            if let Err(e) = local_feature(rule, &c, i..done, cut, at, s, counts) {
                s.hits = hits;
                return Err(e);
            }
        }
        s.clock.to(Phase::Find);
        s.hits = hits;
        let mut next = ordinary;
        for run in cell.pieces[ordinary..end].chunk_by(|a, b| a.feature == b.feature) {
            let pieces = next..next + run.len();
            next = pieces.end;
            let row = run[0].feature;
            if shard
                .view
                .wide_box(row)
                .is_some_and(|b| at.misses(b, (c.probe.ox, c.probe.oy)))
            {
                s.skipped.push((si as u8, wc.shard, row));
                continue;
            }
            gather_pieces(&c, wi, pieces, &mut s.gather);
        }
    }
    Ok(())
}

fn gather_pieces(c: &ScanCell<'_, '_>, wi: usize, pieces: Range<usize>, out: &mut Vec<Gathered>) {
    let cell = &c.wc.view;
    for k in pieces {
        let p = &cell.pieces[k];
        let inside = cell.vertices(k).len() > usize::from(p.left) + usize::from(p.right);
        out.push(Gathered {
            src: c.src,
            shard: c.wc.shard,
            row: p.feature,
            interior: false,
            part: p.part,
            offset: p.offset,
            inside,
            hilbert: cell.hilbert,
            at: wi as u32,
            piece: k as u32,
        });
    }
}

// Cell piece indexes, block rows first, then the passing blocks' pieces.
#[inline(never)]
pub(crate) fn scan_blocks(
    cell: &CellView<'_>,
    pieces: Range<usize>,
    blocks: Range<usize>,
    probe: &Probe,
    t: KeepZoom,
    hits: &mut Vec<u32>,
    counts: &mut Counts,
) {
    let (bbox, keep) = (&cell.bbox[pieces.clone()], &cell.piece_keep[pieces.clone()]);
    let (block_bbox, block_keep) = (&cell.blocks[blocks.clone()], &cell.block_keep[blocks]);
    let (mut opened, mut tested) = (0, 0);
    for (w, (bb, bk)) in block_bbox.chunks(64).zip(block_keep.chunks(64)).enumerate() {
        let mut open = probe.mask(bb, bk, t);
        while open != 0 {
            let first = (w * 64 + open.trailing_zeros() as usize) * BLOCK;
            open &= open - 1;
            let r = first..(first + BLOCK).min(bbox.len());
            (opened, tested) = (opened + 1, tested + r.len());
            let mut hit = probe.mask(&bbox[r.clone()], &keep[r], t);
            while hit != 0 {
                hits.push((pieces.start + first + hit.trailing_zeros() as usize) as u32);
                hit &= hit - 1;
            }
        }
    }
    counts[Counter::BlocksTested] += block_bbox.len() as u64;
    counts[Counter::BlocksOpened] += opened;
    counts[Counter::PiecesTested] += tested as u64;
    counts[Counter::PiecesHit] += hits.len() as u64;
}

pub(super) fn gather_interiors(
    rule: &Rule<'_>,
    si: usize,
    dw: &DatasetWindow<'_>,
    at: &At<'_>,
    out: &mut Vec<Gathered>,
    skipped: &mut Vec<(u8, u16, u32)>,
) {
    let b = CellBox::of(at.region);
    let shards = &rule.sources[si].shards;
    for (ii, w) in dw.interiors_in_rows(b.y0, b.y1) {
        let n = w.node.rect();
        let shift = w.copy * WORLD;
        let r = &at.region;
        if !(n.min_x + shift < r.max_x
            && r.min_x < n.max_x + shift
            && n.min_y < r.max_y
            && r.min_y < n.max_y)
        {
            continue;
        }
        if shards[usize::from(w.shard)]
            .view
            .wide_box(w.row.feature)
            .is_some_and(|b| at.misses(b, copy_offset(at.frame, w.copy)))
        {
            skipped.push((si as u8, w.shard, w.row.feature));
            continue;
        }
        out.push(Gathered {
            src: si as u8,
            shard: w.shard,
            row: w.row.feature,
            interior: true,
            part: w.row.part,
            offset: 0,
            inside: false,
            hilbert: 0,
            at: ii as u32,
            piece: 0,
        });
    }
}

fn local_feature(
    rule: &Rule<'_>,
    c: &ScanCell<'_, '_>,
    g: Range<usize>,
    cut: Cut,
    at: &At<'_>,
    s: &mut UnitScratch,
    counts: &mut Counts,
) -> Result<(), BakeError> {
    let (shard, probe) = (c.shard, &c.probe);
    let cell = &c.wc.view;
    let row = cell.pieces[g.start].feature;
    let Some((prog, saved)) = rule.select(shard, row, &mut s.frame, Some(&mut s.saved), counts)
    else {
        return Ok(());
    };
    let found = Found {
        src: c.src,
        shard: c.wc.shard,
        row,
        prog,
        saved,
    };
    let f = s.out.features.len();
    if g.len() == 1 && probe.inside(cell.bbox[g.start]) && rule.smooth.is_none() {
        match common(&probe.piece(cell, g.start), cut.vertex_t, at, &mut s.out) {
            Common::Ring => {
                counts[Counter::PathCommon] += 1;
                return finish(
                    rule,
                    Clipped {
                        found,
                        f,
                        snapped: true,
                        signed: false,
                    },
                    at,
                    s,
                    counts,
                );
            }
            Common::Collapsed => {
                counts[Counter::PathCommon] += 1;
                counts[Counter::DroppedEmptyAfterClip] += 1;
                return Ok(());
            }
            Common::Undecided => {}
        }
    }
    counts[Counter::PathGeneral] += 1;
    let UnitScratch {
        out,
        kept,
        pins,
        part,
        smooth: rounding,
        clip,
        ..
    } = s;
    kept.clear();
    pins.clear();
    part.on.clear();
    let (pinned, smoothing) = (rule.pins(usize::from(c.src)), rule.smooth.is_some());
    let present = |k: &usize| cell.piece_keep[*k].present(cut.part_t);
    let home = (c.wc.x, c.wc.y) == at.cell;
    let mut w = 0;
    for k in g.clone().filter(present) {
        if home {
            w += i32::from(cell.pieces[k].corner);
        }
        tile_part(
            TilePart {
                n: 1,
                piece: |_| probe.piece(cell, k),
                ring: true,
            },
            &at.edge,
            cut.vertex_t,
            part,
            kept,
            |forced, keep| {
                if smoothing {
                    pins.push(forced || (pinned && keep == KeepZoom::MIN));
                }
            },
        );
    }
    if at.deep {
        let segments = g
            .clone()
            .filter(present)
            .flat_map(|k| probe.piece(cell, k).segments(true));
        w = winding_step(w, at.cell_corner, GridXY::default(), segments);
    }
    if kept.chains.is_empty() && w <= 0 {
        keep_edges(at, found, None, s);
        return Ok(());
    }
    if let Some(sm) = rule.smooth {
        smooth(kept, Some(pins), sm.radius, sm.tol, rounding);
    }
    let signed = clip_close(kept, at.square, w, clip, out);
    if signed {
        counts[Counter::PathSlow] += 1;
    }
    let made = s.feats.len();
    finish(
        rule,
        Clipped {
            found,
            f,
            snapped: false,
            signed,
        },
        at,
        s,
        counts,
    )?;
    keep_edges(at, found, walled(rule, s, made), s);
    Ok(())
}

fn walled(rule: &Rule<'_>, s: &UnitScratch, before: usize) -> Option<u32> {
    (rule.raised.is_some() && s.feats.len() > before).then_some(before as u32)
}

fn keep_edges(at: &At<'_>, found: Found, walls: Option<u32>, s: &mut UnitScratch) {
    let f = s.edge_found.len() as u32;
    for &(bit, a, b, inward) in &s.part.on {
        let (p, q) = (at.grid.shape_point(a), at.grid.shape_point(b));
        let (u, v) = if bit & 3 != 0 { (p.y, q.y) } else { (p.x, q.x) };
        let (lo, hi) = (u.min(v) as u16, u.max(v) as u16);
        if lo < hi {
            s.edge_feat.push((f, bit, lo, hi, inward));
            if let Some(w) = walls.filter(|_| inward) {
                s.walls.push((w, bit, lo, hi));
            }
        }
    }
    if s.edge_feat.last().is_some_and(|e| e.0 == f) {
        s.edge_found.push(found);
    }
}

pub(super) fn general(
    rule: &Rule<'_>,
    window: &Window<'_>,
    at: &At<'_>,
    s: &mut UnitScratch,
    counts: &mut Counts,
) -> Result<(), BakeError> {
    let mut gather = std::mem::take(&mut s.gather);
    gather.sort_unstable();
    let done = settle(rule, window, at, &gather, s, counts);
    gather.clear();
    s.gather = gather;
    done
}

fn settle(
    rule: &Rule<'_>,
    window: &Window<'_>,
    at: &At<'_>,
    gather: &[Gathered],
    s: &mut UnitScratch,
    counts: &mut Counts,
) -> Result<(), BakeError> {
    for group in gather.chunk_by(|a, b| (a.src, a.shard, a.row) == (b.src, b.shard, b.row)) {
        let (si, shard_index, row) = (usize::from(group[0].src), group[0].shard, group[0].row);
        let src = &rule.sources[si];
        let Some(dw) = window.dataset(src.ds) else {
            continue;
        };
        let shard = &src.shards[usize::from(shard_index)];
        let view = &shard.view;
        let cut = rule.cut(shard, row);
        let parts = view.parts(row);
        let part_keep = view.part_keep(row);
        let cell = |e: &Gathered| &dw.cells[e.at as usize];
        let apart = group.iter().all(|e| {
            if e.interior {
                return false;
            }
            let c = cell(e);
            let k = e.piece as usize;
            let p = &c.view.pieces[k];
            p.left == 0
                && p.right == 0
                && parts[p.part as usize].role() == PartRole::Outer
                && !Probe::new(at, c.x, c.y).meets(c.view.bbox[k])
        });
        if apart {
            continue;
        }
        let present = |p: u32| {
            let polygon = parts[p as usize].polygon;
            part_keep[p as usize].present(cut.part_t)
                && (polygon == p || part_keep[polygon as usize].present(cut.part_t))
        };
        let Some((prog, saved)) = rule.select(shard, row, &mut s.frame, Some(&mut s.saved), counts)
        else {
            continue;
        };
        let piece = |e: &Gathered| {
            let c = cell(e);
            Probe::new(at, c.x, c.y).piece(&c.view, e.piece as usize)
        };
        let home = |e: &Gathered| {
            let c = cell(e);
            (c.x, c.y) == at.cell
        };
        let holds = |e: &Gathered| {
            let w = &dw.interiors[e.at as usize];
            let (x, y) = at.cell;
            let up = BASE_LEVEL - w.node.z;
            x.div_euclid(CELLS) == w.copy
                && (x.rem_euclid(CELLS) as u32) >> up == w.node.x
                && y >> up == w.node.y
        };
        let UnitScratch {
            out,
            kept,
            pins,
            part,
            smooth: rounding,
            clip,
            ..
        } = &mut *s;
        kept.clear();
        pins.clear();
        part.on.clear();
        let (pinned, smoothing) = (rule.pins(si), rule.smooth.is_some());
        let mut w = 0;
        for ring in group.chunk_by(|a, b| (a.interior, a.part) == (b.interior, b.part)) {
            let p = ring[0].part;
            if !present(p) {
                continue;
            }
            if ring[0].interior {
                if let Some(e) = ring.iter().find(|e| holds(e)) {
                    w += i32::from(dw.interiors[e.at as usize].row.winding);
                }
                continue;
            }
            if let Some(e) = ring.iter().find(|e| home(e)) {
                w += i32::from(cell(e).view.pieces[e.piece as usize].corner);
            }
            tile_part(
                TilePart {
                    n: ring.len(),
                    piece: |i| piece(&ring[i]),
                    ring: true,
                },
                &at.edge,
                cut.vertex_t,
                part,
                kept,
                |forced, keep| {
                    if smoothing {
                        pins.push(forced || (pinned && keep == KeepZoom::MIN));
                    }
                },
            );
        }
        if at.deep {
            let segments = group
                .iter()
                .filter(|e| !e.interior && present(e.part))
                .flat_map(|e| piece(e).segments(true));
            w = winding_step(w, at.cell_corner, GridXY::default(), segments);
        }
        let found = Found {
            src: si as u8,
            shard: shard_index,
            row,
            prog,
            saved,
        };
        if kept.chains.is_empty() && w <= 0 {
            keep_edges(at, found, None, s);
            continue;
        }
        counts[Counter::PathGeneral] += 1;
        let f = out.features.len();
        if let Some(sm) = rule.smooth {
            smooth(kept, Some(pins), sm.radius, sm.tol, rounding);
        }
        let signed = clip_close(kept, at.square, w, clip, out);
        if signed {
            counts[Counter::PathSlow] += 1;
        }
        let made = s.feats.len();
        finish(
            rule,
            Clipped {
                found,
                f,
                snapped: false,
                signed,
            },
            at,
            s,
            counts,
        )?;
        keep_edges(at, found, walled(rule, s, made), s);
    }
    Ok(())
}
