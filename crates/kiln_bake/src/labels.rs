use std::io::Write;
use std::ops::Range;

use kiln_core::{Counter, Counts, GRID_SHIFT, GridXY, Node};
use tessera::{Candidate, LabelLayer, Layer, MAX_CANDIDATES, NO_LANGUAGE, Texts, Tile};

use crate::BakeError;
use crate::attrs::Columns;
use crate::rule::{LabelCells, LayerOut, OutType, Rule};
use crate::unit::Unit;

const LAST: i32 = tessera::GRID as i32 - 1;

// The rule, layer, languages and tile a label unit is baked for.
#[derive(Clone, Copy)]
pub(crate) struct LabelUnit<'a> {
    pub rule: &'a Rule<'a>,
    pub layer: &'a LayerOut,
    pub languages: &'a [String],
    pub tile: Node,
}

// Anchor in frame grid steps (for the cap) and on the tile grid; its path's points are in `LabelScratch::path`.
#[derive(Clone, Debug)]
pub(crate) struct Offer {
    pub row: u32,
    pub id: u64,
    pub at: GridXY,
    pub on_tile: [i16; 2],
    pub path: Range<u32>,
    pub view: u16,
}

// One thread's buffers for label units; nothing in them outlives a unit but capacity.
#[derive(Default)]
pub(crate) struct LabelScratch {
    pub offers: Vec<Offer>,
    pub path: Vec<[i16; 2]>,
    kept: Vec<Kept>,
    at: Vec<GridXY>,
    order: Vec<u32>,
    cells: Vec<u32>,
    digits: Vec<u8>,
}

#[derive(Clone, Copy)]
struct Kept {
    rank: u32,
    id: u64,
    offer: u32,
    class: u8,
    local: u8,
}

// The anchor on the tile grid, kept inside the tile: the half-open tile rounds onto its far edge.
#[inline]
pub(crate) fn on_tile(p: GridXY) -> [i16; 2] {
    [p.x.clamp(0, LAST) as i16, p.y.clamp(0, LAST) as i16]
}

// A text Tessera stores: non-empty UTF-8 with no control character.
fn stored(text: &[u8]) -> bool {
    !text.is_empty() && std::str::from_utf8(text).is_ok_and(|t| !t.chars().any(char::is_control))
}

// The offers whose rows show, with a name, in rank then id order, capped by the label grid, as the tile's label layer.
pub(crate) fn emit(
    unit: LabelUnit<'_>,
    cols: &Columns,
    s: &mut LabelScratch,
    counts: &mut Counts,
    out: &mut Tile,
) -> Result<Unit, BakeError> {
    let LabelUnit {
        rule,
        layer,
        languages,
        tile,
    } = unit;
    let lr = rule.label.as_ref().expect("a label layer's rule");
    let bases = layer
        .views
        .as_ref()
        .map_or(layer.classes.len(), |v| v.bases);
    let rank_column = cols.rank_column();
    s.kept.clear();
    for (i, o) in s.offers.iter().enumerate() {
        if !cols.shown(o.row) || !cols.text(lr.name, o.row).is_some_and(stored) {
            continue;
        }
        let class_error = || BakeError::Class {
            tile,
            layer: layer.name.clone(),
            class: cols
                .text(0, o.row)
                .map(|v| String::from_utf8_lossy(v).into_owned()),
        };
        let base = cols
            .text(0, o.row)
            .and_then(|v| {
                layer.classes[..bases]
                    .iter()
                    .position(|c| c.as_bytes() == v)
            })
            .ok_or_else(class_error)?;
        let class = match &layer.views {
            None => u8::try_from(base).ok(),
            Some(views) => views.class(base, o.view),
        }
        .ok_or_else(class_error)?;
        let rank = cols.get(rank_column, o.row).map(|w| w as i64);
        let rank = rank
            .and_then(|r| u32::try_from(r).ok())
            .ok_or_else(|| BakeError::Rank {
                tile,
                layer: layer.name.clone(),
                rank,
            })?;
        let local = match lr.language.and_then(|c| cols.text(c, o.row)) {
            None => NO_LANGUAGE,
            Some(tag) => languages
                .iter()
                .position(|l| l.as_bytes() == tag)
                .map(|l| l as u8)
                .ok_or_else(|| BakeError::Language {
                    tile,
                    layer: layer.name.clone(),
                    tag: String::from_utf8_lossy(tag).into_owned(),
                })?,
        };
        s.kept.push(Kept {
            rank,
            id: o.id,
            offer: i as u32,
            class,
            local,
        });
    }
    s.kept.sort_unstable_by_key(|k| (k.rank, k.id, k.offer));
    let before = s.kept.len();
    s.kept.dedup_by_key(|k| k.id);
    counts[Counter::IdCollisions] += (before - s.kept.len()) as u64;
    s.order.clear();
    s.order.extend(0..s.kept.len() as u32);
    if let Some(g) = rule.grid {
        s.at.clear();
        s.at.extend(s.kept.iter().map(|k| s.offers[k.offer as usize].at));
        counts[Counter::PointsDroppedGrid] += thin(g, tile.z, &s.at, &mut s.order, &mut s.cells);
    }
    if s.order.len() > MAX_CANDIDATES {
        counts[Counter::PointsDroppedGrid] += (s.order.len() - MAX_CANDIDATES) as u64;
        s.order.truncate(MAX_CANDIDATES);
    }
    if s.order.is_empty() {
        return Ok(Unit::Empty);
    }
    let mut l = LabelLayer {
        layer: rule.layer,
        candidates: Vec::with_capacity(s.order.len()),
        path: Vec::new(),
        texts: vec![Texts::default(); languages.len() + 2],
    };
    let codes = languages.len() + 1;
    for (ci, &k) in (0u16..).zip(&s.order) {
        let k = s.kept[k as usize];
        let o = &s.offers[k.offer as usize];
        let path = &s.path[o.path.start as usize..o.path.end as usize];
        l.candidates.push(Candidate {
            id: k.id,
            rank: k.rank,
            at: o.on_tile,
            path: path.len() as u16,
            class: k.class,
            local: k.local,
        });
        l.path.extend_from_slice(path);
        let name = cols.text(lr.name, o.row).expect("kept with a name");
        push(&mut l.texts[0], ci, name);
        for j in 0..lr.languages {
            match cols.text(lr.name + 1 + j, o.row) {
                Some(t) if t == name => push(&mut l.texts[1 + j], ci, &[]),
                Some(t) if stored(t) => push(&mut l.texts[1 + j], ci, t),
                _ => {}
            }
        }
        let Some(c) = lr.code else { continue };
        let code = match rule.outputs.columns[c].1 {
            OutType::I64 => cols.get(c, o.row).map(|w| {
                s.digits.clear();
                write!(s.digits, "{}", w as i64).expect("a Vec takes every write");
                &s.digits[..]
            }),
            _ => cols.text(c, o.row),
        };
        if let Some(code) = code.filter(|t| stored(t)) {
            push(&mut l.texts[codes], ci, code);
        }
    }
    let n = l.candidates.len() as u64;
    counts[Counter::PointsOut] += n;
    counts[Counter::FeaturesOut] += n;
    counts[Counter::VerticesOut] += n + l.path.len() as u64;
    out.layers.push(Layer::Labels(l));
    Ok(Unit::Data)
}

fn push(t: &mut Texts, candidate: u16, text: &[u8]) {
    t.at.push(candidate);
    t.bytes.extend_from_slice(text);
    t.ends.push(t.bytes.len() as u32);
}

// The first `limit` points of each label cell, `level` levels below the tile, in `order`; `count` is zero after.
pub(crate) fn thin(
    g: LabelCells,
    z: u8,
    points: &[GridXY],
    order: &mut Vec<u32>,
    count: &mut Vec<u32>,
) -> u64 {
    let side = 32 - GRID_SHIFT - u32::from(z);
    let shift = side.saturating_sub(g.level);
    let level = side - shift;
    let cell = |p: GridXY| ((p.y as usize >> shift) << level) | (p.x as usize >> shift);
    if count.len() < 1 << (2 * level) {
        count.resize(1 << (2 * level), 0);
    }
    let before = order.len();
    order.retain(|&f| {
        let c = &mut count[cell(points[f as usize])];
        *c += 1;
        *c <= g.limit
    });
    for &p in points {
        count[cell(p)] = 0;
    }
    (before - order.len()) as u64
}
