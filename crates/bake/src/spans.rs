#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use kiln_core::{GridXY, KeepZoom};
use kiln_store::FeatureView;

use crate::features::{OutFeature, TupleFn, UnitFeatures};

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
    todo!()
}
