#![allow(dead_code)] // skeleton: remove once the unit uses it

use kiln_core::{GridXY, KeepZoom};
use kiln_store::{FeatureView, TupleView, Value};

use crate::features::{OutFeature, OutValue, TupleFn, UnitFeatures};

// One joined stroke part in the unit frame, as assembled.
pub(crate) struct StrokePart<'a> {
    pub feature: FeatureView<'a>,
    // Every stored vertex of the joined part in stroke order, with keep-zooms and stroke-vertex indices.
    pub xy: &'a [GridXY],
    pub keep: &'a [KeepZoom],
    pub index: &'a [u32],
    // Indexes into `xy` of the vertices the keep filter kept, in order.
    pub kept: &'a [u32],
}

// One output attribute that comes from the range tuple.
pub(crate) struct SpanField {
    // Index into the rule's output attributes.
    pub out: usize,
    pub from: SpanFrom,
}

pub(crate) enum SpanFrom {
    // A tuple field, e.g. "subclass" or "road_flags.whole".
    Field(String),
    Fn(TupleFn),
}

// Appends one line feature per span: a copy of `base` with the span fields filled in.
// Tuples come from `part.feature.tuple(range.tuple)`.
pub(crate) fn spans(
    part: &StrokePart<'_>,
    fields: &[SpanField],
    base: &OutFeature,
    out: &mut UnitFeatures,
) {
    let (Some(&first), Some(&last)) = (part.kept.first(), part.kept.last()) else {
        return;
    };
    let (first, last) = (first as usize, last as usize);
    let (from, to) = (part.index[first], part.index[last]);
    let feature = &part.feature;
    let project = |t: u32| -> Vec<Option<OutValue>> {
        let tuple = feature.tuple(t);
        fields.iter().map(|f| f.from.value(&tuple)).collect()
    };

    // Span starts as (position in xy, projected values); equal neighbours joined.
    let mut starts: Vec<(usize, Vec<Option<OutValue>>)> = Vec::new();
    for r in 0..feature.range_count() {
        let range = feature.range(r);
        let next = (r + 1 < feature.range_count()).then(|| feature.range(r + 1).start);
        if next.is_some_and(|n| n <= from) || range.start >= to {
            continue;
        }
        let at = if range.start <= from {
            first
        } else {
            part.index.partition_point(|&i| i < range.start)
        };
        let values = project(range.tuple);
        if starts.last().is_none_or(|(_, v)| *v != values) {
            starts.push((at, values));
        }
    }

    let mut ends = starts.iter().skip(1).map(|(at, _)| *at).chain([last]);
    let mut start = point(part, first);
    for (at, values) in &starts {
        let end_at = ends.next().unwrap_or(last);
        let end = point(part, end_at);
        let xy0 = out.lines.xy.len() as u32;
        out.lines.xy.push(start);
        let inner = part
            .kept
            .iter()
            .map(|&k| k as usize)
            .skip_while(|&k| k <= *at)
            .take_while(|&k| k < end_at);
        for k in inner.map(|k| part.xy[k]).chain([end]) {
            if out.lines.xy.last() != Some(&k) {
                out.lines.xy.push(k);
            }
        }
        start = end;
        let xy1 = out.lines.xy.len() as u32;
        if xy1 - xy0 < 2 {
            out.lines.xy.truncate(xy0 as usize);
            continue;
        }
        let line = out.lines.lines.len() as u32;
        out.lines.lines.push(xy0..xy1);
        let geom = out.lines.features.len() as u32;
        out.lines.features.push(line..line + 1);
        let mut feature = base.clone();
        for (f, v) in fields.iter().zip(values) {
            feature.attrs[f.out] = v.clone();
        }
        feature.geom = geom;
        out.features.push(feature);
    }
}

impl SpanFrom {
    fn value(&self, tuple: &TupleView<'_>) -> Option<OutValue> {
        match self {
            SpanFrom::Field(path) => match tuple.attr(path)? {
                Value::Bool(v) => Some(OutValue::Bool(v)),
                Value::Int(v) => Some(OutValue::I64(v)),
                Value::Float(v) => Some(OutValue::F64(v)),
                Value::Str(v) => Some(OutValue::Str(v.to_owned())),
                Value::StrList(_) | Value::StrMap(_) => None,
            },
            SpanFrom::Fn(f) => f(tuple),
        }
    }
}

// The vertex at `at`, or, when the keep filter dropped it, its projection onto the kept segment over it.
fn point(part: &StrokePart<'_>, at: usize) -> GridXY {
    let p = part.xy[at];
    let k = part.kept.partition_point(|&k| (k as usize) < at);
    if part.kept.get(k).is_some_and(|&k| k as usize == at) || k == 0 || k == part.kept.len() {
        return p;
    }
    let (a, b) = (
        part.xy[part.kept[k - 1] as usize],
        part.xy[part.kept[k] as usize],
    );
    let d = |u: i32, v: i32| i64::from(u) - i64::from(v);
    let (dx, dy) = (d(b.x, a.x), d(b.y, a.y));
    let len2 = dx * dx + dy * dy;
    if len2 == 0 {
        return a;
    }
    let dot = d(p.x, a.x) * dx + d(p.y, a.y) * dy;
    let t = (dot as f64 / len2 as f64).clamp(0.0, 1.0);
    GridXY {
        x: a.x + (t * dx as f64).round_ties_even() as i32,
        y: a.y + (t * dy as f64).round_ties_even() as i32,
    }
}
