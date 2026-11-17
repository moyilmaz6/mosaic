use kiln_core::report::{Counters, Run};
use kiln_core::{
    BASE_LEVEL, ClassCode, ClassKey, DatasetId, GeomKind, GersId, KeepZoom, WorldXY, grid_point,
    unproject,
};
use kiln_geom::{PartGeom, PieceSink, cut};
use kiln_settings::{AttrKind, DatasetSettings, IngestSettings};
use kiln_store::{AttrValue, PartRole, PartRow};
use rayon::prelude::*;

use crate::map::{bump, class_code, keep_feature, part_size, tiebreak};
use crate::plan::IngestPlan;
use crate::records::{FeatureRec, InteriorRec, LineRec, PieceRec, RangedValue};
use crate::runs::{RunReader, RunWriter, Sorter, next_if};
use crate::{
    Facts, IngestCtx, IngestError, Pass, Result, WholeFeature, WholePart, WholeRange, WorkFile,
};

const EARTH_RADIUS_M: f64 = 6_371_008.8;
const NONE: u32 = u32::MAX;

// Line records per join cell into strokes (`cell_strokes`), then cut into pieces.
pub(crate) fn run(ctx: &IngestCtx, run: &mut Run) -> Result<()> {
    let plan = IngestPlan::load(ctx)?;
    let max_zoom = ctx.settings.limits.max_zoom;
    let budget = (ctx.memory_mb << 20) / 2 / 2;
    let mut pieces = Sorter::<PieceRec>::new(&ctx.work_dir, budget);
    let mut features = Sorter::<FeatureRec>::new(&ctx.work_dir, budget);
    let datasets: Vec<(u8, DatasetId)> = ctx
        .settings
        .datasets
        .keys()
        .filter(|ds| ds.kind == GeomKind::Line)
        .map(|ds| (ctx.dataset_code(*ds), *ds))
        .collect();
    let mut lines = RunReader::<LineRec>::open(&ctx.work_file(WorkFile::Lines))?.peekable();
    let mut counters = Counters::new();
    let mut strokes = Vec::new();
    while let Some(first) = lines.next().transpose()? {
        let cell = (first.ds, first.join_cell);
        let mut group = vec![first];
        while let Some(l) = next_if(&mut lines, |l| (l.ds, l.join_cell) == cell)? {
            group.push(l);
        }
        let (code, ds) = *datasets
            .iter()
            .find(|(code, _)| *code == cell.0)
            .ok_or_else(|| {
                IngestError::Source(format!("line records of unknown dataset code {}", cell.0))
            })?;
        cell_strokes(ds, &group, plan.classes(ds), &ctx.settings, &mut strokes);
        let cuts = strokes
            .par_drain(..)
            .map_init(PieceSink::default, |sink, wf| {
                let class = class_code(&plan, &wf)?;
                Ok(cut_stroke(wf, code, class, max_zoom, sink))
            })
            .collect::<Result<Vec<_>>>()?;
        for c in cuts {
            c.counters
                .into_iter()
                .for_each(|(k, n)| bump(&mut counters, k, n));
            c.pieces.into_iter().try_for_each(|p| pieces.push(p))?;
            features.push(c.feature)?;
        }
    }
    pieces.finish(&ctx.work_file(WorkFile::Pieces(Pass::Strokes)))?;
    features.finish(&ctx.work_file(WorkFile::Features(Pass::Strokes)))?;
    RunWriter::<InteriorRec>::create(&ctx.work_file(WorkFile::Interiors(Pass::Strokes)))?
        .finish()?;
    run.add_counters(&counters);
    Ok(())
}

// The strokes of one join cell, whole, with ranges, vertex keep-zooms and part keep; also used by
// `whole_features`. `lines`: the cell's records in id order; `classes`: the dataset's class dictionary.
pub(crate) fn cell_strokes(
    ds: DatasetId,
    lines: &[LineRec],
    classes: &[ClassKey],
    settings: &IngestSettings,
    out: &mut Vec<WholeFeature>,
) {
    let Some(dataset) = settings.datasets.get(&ds) else {
        return;
    };
    let mut unique: Vec<&LineRec> = lines.iter().collect();
    unique.dedup_by_key(|l| (l.id, l.source_part));
    let lines: Vec<Line> = unique
        .par_iter()
        .map(|rec| Line::new(rec, dataset))
        .collect();
    let cos_limit = settings.limits.stroke_max_deflection_deg.to_radians().cos();
    let partner = pair_ends(&lines, cos_limit);
    let chains = walk(&lines, &partner);
    let first = out.len();
    out.par_extend(chains.par_iter().map(|chain| {
        let mut wf = stroke(ds, &lines, chain, classes);
        keep_feature(&mut wf, &[], &settings.limits);
        wf
    }));
    out[first..].sort_unstable_by_key(|wf| (wf.id, wf.source_part));
}

// One source line part with its range boundaries inserted and its ranges, coalesced.
struct Line {
    key: (GersId, u32),
    class: ClassCode,
    xy: Vec<WorldXY>,
    // (start vertex, tuple values); the first starts at 0.
    ranges: Vec<(u32, Vec<Option<AttrValue>>)>,
}

// A ranged value with its extent in vertex positions of the line.
struct Extent<'a> {
    value: &'a RangedValue,
    from: u32,
    to: u32,
    whole: bool,
}

impl Line {
    fn new(rec: &LineRec, dataset: &DatasetSettings) -> Line {
        let span = |r: &RangedValue| {
            r.between
                .filter(|b| b.iter().all(|f| f.is_finite()))
                .map(|[a, b]| [a.min(b).clamp(0.0, 1.0), a.max(b).clamp(0.0, 1.0)])
        };
        let mut fractions: Vec<f64> = rec
            .ranged
            .iter()
            .filter_map(span)
            .flatten()
            .filter(|f| *f > 0.0 && *f < 1.0)
            .collect();
        fractions.sort_by(f64::total_cmp);
        fractions.dedup();
        let (xy, at) = insert_boundaries(&rec.xy, &fractions);
        let last = (xy.len() - 1) as u32;
        let position = |f: f64| match f {
            f if f <= 0.0 => 0,
            f if f >= 1.0 => last,
            f => at[fractions.partition_point(|g| *g < f)],
        };
        let extents: Vec<Extent> = rec
            .ranged
            .iter()
            .map(|value| {
                let [a, b] = span(value).unwrap_or([0.0, 1.0]);
                Extent {
                    value,
                    from: position(a),
                    to: position(b),
                    whole: a <= 0.0 && b >= 1.0,
                }
            })
            .collect();
        let mut starts: Vec<u32> = extents
            .iter()
            .flat_map(|e| [e.from, e.to])
            .chain([0])
            .filter(|p| *p < last)
            .collect();
        starts.sort_unstable();
        starts.dedup();
        let mut ranges: Vec<(u32, Vec<Option<AttrValue>>)> = Vec::with_capacity(starts.len());
        for (k, &from) in starts.iter().enumerate() {
            let to = starts.get(k + 1).copied().unwrap_or(last);
            let values = tuple(rec, dataset, &extents, from, to);
            if ranges.last().is_none_or(|(_, v)| *v != values) {
                ranges.push((from, values));
            }
        }
        Line {
            key: (rec.id, rec.source_part),
            class: rec.class,
            xy,
            ranges,
        }
    }

    fn last(&self) -> usize {
        self.xy.len() - 1
    }

    // End 0 is the first vertex, end 1 the last.
    fn end(&self, end: u32) -> WorldXY {
        self.xy[if end == 0 { 0 } else { self.last() }]
    }

    // From the end's vertex to its neighbour along the line.
    fn away(&self, end: u32) -> (i64, i64) {
        let (at, next) = if end == 0 {
            (0, 1)
        } else {
            (self.last(), self.last() - 1)
        };
        let (a, b) = (self.xy[at], self.xy[next]);
        (
            i64::from(b.x) - i64::from(a.x),
            i64::from(b.y) - i64::from(a.y),
        )
    }
}

// The line with a vertex at each fraction (cos-latitude-scaled length, on the grid), and the
// vertex position of each fraction. A boundary on an existing vertex or on an earlier boundary uses it.
fn insert_boundaries(xy: &[WorldXY], fractions: &[f64]) -> (Vec<WorldXY>, Vec<u32>) {
    let mut out = Vec::with_capacity(xy.len() + fractions.len());
    let mut at = Vec::with_capacity(fractions.len());
    if fractions.is_empty() {
        out.extend_from_slice(xy);
        return (out, at);
    }
    let lengths: Vec<f64> = xy
        .windows(2)
        .map(|w| {
            let (dx, dy) = delta(w[0], w[1]);
            let mid = WorldXY {
                x: w[0].x,
                y: ((u64::from(w[0].y) + u64::from(w[1].y)) / 2) as u32,
            };
            dx.hypot(dy) * unproject(mid).1.to_radians().cos()
        })
        .collect();
    let total: f64 = lengths.iter().sum();
    let mut next = fractions.iter().peekable();
    let mut from = 0.0;
    for (i, len) in lengths.iter().enumerate() {
        let (a, b) = (xy[i], xy[i + 1]);
        out.push(a);
        let to = from + len;
        let last_segment = i + 2 == xy.len();
        while let Some(&&f) = next.peek() {
            let t = f * total;
            if t > to && !last_segment {
                break;
            }
            next.next();
            let s = ((t - from) / len).clamp(0.0, 1.0);
            let (dx, dy) = delta(a, b);
            let p = grid_point(f64::from(a.x) + s * dx, f64::from(a.y) + s * dy);
            if p == b {
                at.push(out.len() as u32);
            } else {
                if Some(&p) != out.last() {
                    out.push(p);
                }
                at.push((out.len() - 1) as u32);
            }
        }
        from = to;
    }
    out.push(xy[xy.len() - 1]);
    (out, at)
}

fn delta(a: WorldXY, b: WorldXY) -> (f64, f64) {
    (
        f64::from(b.x) - f64::from(a.x),
        f64::from(b.y) - f64::from(a.y),
    )
}

// Tuple values of the line between vertices `from` and `to`: `attributes`, then `range_attributes`.
fn tuple(
    rec: &LineRec,
    dataset: &DatasetSettings,
    extents: &[Extent],
    from: u32,
    to: u32,
) -> Vec<Option<AttrValue>> {
    let mut values = Vec::with_capacity(dataset.attributes.len() + dataset.range_attributes.len());
    for (i, spec) in dataset.attributes.iter().enumerate() {
        values.push(rec.attrs.get(i).cloned().flatten());
        if spec.kind == AttrKind::Flags {
            values.push(None);
        }
    }
    for (i, spec) in dataset.range_attributes.iter().enumerate() {
        let mut covering = extents
            .iter()
            .filter(|e| usize::from(e.value.attr) == i && e.from <= from && to <= e.to);
        if spec.kind == AttrKind::Flags {
            let (mut whole, mut part) = (Vec::new(), Vec::new());
            for e in covering {
                if let AttrValue::StrList(flags) = &e.value.value {
                    if e.whole { &mut whole } else { &mut part }.extend(flags.iter().cloned());
                }
            }
            values.extend([flag_set(whole), flag_set(part)]);
        } else {
            let first = covering.next();
            let ranged = first
                .filter(|e| !e.whole)
                .or_else(|| covering.find(|e| !e.whole))
                .or(first);
            values.push(ranged.map(|e| e.value.value.clone()));
        }
    }
    values
}

fn flag_set(mut flags: Vec<String>) -> Option<AttrValue> {
    flags.sort_unstable();
    flags.dedup();
    (!flags.is_empty()).then_some(AttrValue::StrList(flags))
}

// For each end (2 per line: first, last vertex) its partner end, or NONE. Ends of one class at one
// point pair: two join; more pair greedily by straightest continuation under the limit, ties by id.
fn pair_ends(lines: &[Line], cos_limit: f64) -> Vec<u32> {
    let mut ends: Vec<u32> = (0..2 * lines.len() as u32).collect();
    let node = |e: u32| {
        let l = &lines[(e / 2) as usize];
        (l.class, l.end(e % 2))
    };
    let order = |e: u32| (node(e), lines[(e / 2) as usize].key, e % 2);
    ends.par_sort_unstable_by_key(|&e| order(e));
    let mut partner = vec![NONE; ends.len()];
    let mut pairs = Vec::new();
    for group in ends.chunk_by(|&a, &b| node(a) == node(b)) {
        if let [a, b] = *group {
            partner[a as usize] = b;
            partner[b as usize] = a;
            continue;
        }
        pairs.clear();
        for (i, &a) in group.iter().enumerate() {
            for &b in &group[i + 1..] {
                let c = straightness(lines, a, b);
                if c > cos_limit {
                    pairs.push((c, a, b));
                }
            }
        }
        pairs.sort_by(|x, y| {
            y.0.total_cmp(&x.0)
                .then_with(|| order(x.1).cmp(&order(y.1)))
                .then_with(|| order(x.2).cmp(&order(y.2)))
        });
        for &(_, a, b) in &pairs {
            if partner[a as usize] == NONE && partner[b as usize] == NONE {
                partner[a as usize] = b;
                partner[b as usize] = a;
            }
        }
    }
    partner
}

// Cosine of the deflection when arriving along end `a` and leaving along end `b`: 1 is straight on.
fn straightness(lines: &[Line], a: u32, b: u32) -> f64 {
    let (ax, ay) = lines[(a / 2) as usize].away(a % 2);
    let (bx, by) = lines[(b / 2) as usize].away(b % 2);
    let (ax, ay, bx, by) = (
        i128::from(ax),
        i128::from(ay),
        i128::from(bx),
        i128::from(by),
    );
    let dot = -(ax * bx + ay * by) as f64;
    let norms = ((ax * ax + ay * ay) as f64).sqrt() * ((bx * bx + by * by) as f64).sqrt();
    dot / norms
}

// One stroke: its lines in stroke order, each with its direction (true = as in the source).
type Chain = Vec<(usize, bool)>;

// Open strokes run from the smaller end; a closed stroke starts at its smallest-id line, forward.
fn walk(lines: &[Line], partner: &[u32]) -> Vec<Chain> {
    let mut seen = vec![false; lines.len()];
    let mut chains = Vec::new();
    let follow = |entry: u32, seen: &mut [bool]| -> Chain {
        let start = (entry / 2) as usize;
        let mut chain = Vec::new();
        let mut e = entry;
        loop {
            let l = (e / 2) as usize;
            seen[l] = true;
            chain.push((l, e.is_multiple_of(2)));
            let next = partner[(e ^ 1) as usize];
            if next == NONE || (next / 2) as usize == start {
                return chain;
            }
            e = next;
        }
    };
    let terminal = |e: u32| {
        let l = &lines[(e / 2) as usize];
        (l.end(e % 2), l.key, e % 2)
    };
    for e in 0..partner.len() as u32 {
        if partner[e as usize] != NONE || seen[(e / 2) as usize] {
            continue;
        }
        let mut chain = follow(e, &mut seen);
        let &(l, forward) = chain.last().expect("a chain has a line");
        let exit = 2 * l as u32 + u32::from(forward);
        if terminal(exit) < terminal(e) {
            chain.reverse();
            chain.iter_mut().for_each(|(_, f)| *f = !*f);
        }
        chains.push(chain);
    }
    for l in 0..lines.len() {
        if !seen[l] {
            chains.push(follow(2 * l as u32, &mut seen));
        }
    }
    chains
}

// The whole stroke of one chain: vertices numbered in stroke order, ranges coalesced, facts.
fn stroke(ds: DatasetId, lines: &[Line], chain: &Chain, classes: &[ClassKey]) -> WholeFeature {
    let mut xy: Vec<WorldXY> = Vec::new();
    let mut ranges: Vec<WholeRange> = Vec::new();
    let mut push = |start: usize, values: &Vec<Option<AttrValue>>| {
        if ranges.last().is_none_or(|r| r.values != *values) {
            ranges.push(WholeRange {
                start: start as u32,
                values: values.clone(),
            });
        }
    };
    for &(l, forward) in chain {
        let line = &lines[l];
        let offset = xy.len().saturating_sub(1);
        let skip = usize::from(!xy.is_empty());
        let last = line.last();
        if forward {
            xy.extend(&line.xy[skip..]);
            for (start, values) in &line.ranges {
                push(offset + *start as usize, values);
            }
        } else {
            xy.extend(line.xy.iter().rev().skip(skip));
            let mut end = last;
            for (start, values) in line.ranges.iter().rev() {
                push(offset + last - end, values);
                end = *start as usize;
            }
        }
    }
    let line = &lines[chain[0].0];
    let (id, source_part) = chain
        .iter()
        .map(|&(l, _)| lines[l].key)
        .min()
        .unwrap_or(line.key);
    WholeFeature {
        ds,
        id,
        source_part,
        class: classes
            .get(usize::from(line.class.0))
            .cloned()
            .unwrap_or_default(),
        attrs: Vec::new(),
        ranges,
        facts: Facts {
            area_m2: 0.0,
            length_m: length_m(&xy),
            tiebreak: tiebreak(xy[0]),
        },
        parts: vec![WholePart {
            role: PartRole::Line,
            polygon: 0,
            xy,
            keep: None,
            vertex_keep: Vec::new(),
        }],
    }
}

// Geodesic length on the sphere, by haversine.
fn length_m(xy: &[WorldXY]) -> f64 {
    xy.windows(2)
        .map(|w| {
            let (lon1, lat1) = unproject(w[0]);
            let (lon2, lat2) = unproject(w[1]);
            let (p1, p2) = (lat1.to_radians(), lat2.to_radians());
            let h = ((p2 - p1) / 2.0).sin().powi(2)
                + p1.cos() * p2.cos() * ((lon2 - lon1).to_radians() / 2.0).sin().powi(2);
            2.0 * EARTH_RADIUS_M * h.sqrt().min(1.0).asin()
        })
        .sum()
}

// One stroke cut into z13 pieces and its feature row.
struct StrokeCut {
    pieces: Vec<PieceRec>,
    feature: FeatureRec,
    counters: Counters,
}

// Drops vertices never kept at max_zoom except range boundaries, then cuts with staircases.
fn cut_stroke(
    wf: WholeFeature,
    ds: u8,
    class: ClassCode,
    max_zoom: u8,
    sink: &mut PieceSink,
) -> StrokeCut {
    let threshold = KeepZoom::threshold(max_zoom, 1.0);
    let part = &wf.parts[0];
    let mut counters = Counters::new();
    bump(&mut counters, "strokes.written", 1);
    let (mut xy, mut index, mut keep) = (Vec::new(), Vec::new(), Vec::new());
    let mut boundaries = wf.ranges.iter().map(|r| r.start).peekable();
    for (i, (v, k)) in (0u32..).zip(part.xy.iter().zip(&part.vertex_keep)) {
        let boundary = boundaries.next_if_eq(&i).is_some();
        if boundary || k.present(threshold) {
            xy.push(*v);
            index.push(i);
            keep.push(*k);
        }
    }
    bump(
        &mut counters,
        "vertices.never_kept",
        (part.xy.len() - xy.len()) as u64,
    );
    sink.clear();
    cut(
        &PartGeom {
            xy: &xy,
            index: &index,
            closed: false,
        },
        &keep,
        BASE_LEVEL,
        sink,
    );
    if sink.pieces.len() > 1 {
        bump(&mut counters, "pieces.cut", sink.pieces.len() as u64);
    }
    let tiebreak = wf.facts.tiebreak;
    let pieces = sink
        .pieces
        .iter()
        .map(|piece| {
            bump(
                &mut counters,
                "staircase.entries",
                u64::from(piece.left) + u64::from(piece.right),
            );
            let r = piece.xy.start as usize..piece.xy.end as usize;
            PieceRec {
                ds,
                level: piece.node.z,
                hilbert: piece.node.hilbert(),
                class,
                tiebreak,
                id: wf.id,
                source_part: wf.source_part,
                part: 0,
                offset: piece.offset,
                left: piece.left,
                right: piece.right,
                xy: sink.xy[r.clone()].to_vec(),
                keep: sink.keep[r.clone()].to_vec(),
                index: sink.index[r].to_vec(),
            }
        })
        .collect();
    let row = PartRow {
        keep: part.keep.unwrap_or(KeepZoom::NEVER),
        role: PartRole::Line,
        polygon: 0,
        size: part_size(part),
    };
    StrokeCut {
        pieces,
        feature: FeatureRec {
            ds,
            tiebreak,
            id: wf.id,
            source_part: wf.source_part,
            class,
            area_m2: 0.0,
            length_m: wf.facts.length_m,
            parts: vec![row],
            ranges: wf.ranges,
            attrs: Vec::new(),
        },
        counters,
    }
}
