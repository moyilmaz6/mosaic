use std::cmp::Ordering;

use crate::LayerZoomRule;
use crate::features::{OutFeature, OutValue};
use crate::rule::SortKey;

// Layer order: the layer's sort_by ("$class_order" or an output attribute), then tiebreak, then id.
pub(crate) fn layer_order(rule: &LayerZoomRule, a: &OutFeature, b: &OutFeature) -> Ordering {
    rule.sort_by
        .iter()
        .map(|key| match *key {
            SortKey::ClassOrder => a.class_order.cmp(&b.class_order),
            SortKey::Attr(i) => cmp_value(a.attrs[i].as_ref(), b.attrs[i].as_ref()),
        })
        .find(|o| o.is_ne())
        .unwrap_or(Ordering::Equal)
        .then(a.tiebreak.cmp(&b.tiebreak))
        .then(a.id.cmp(&b.id))
}

// Values ascending, numbers compared across types, nulls last.
pub(crate) fn cmp_value(a: Option<&OutValue>, b: Option<&OutValue>) -> Ordering {
    use OutValue::{Bool, F64, I64, Str};
    let rank = |v: Option<&OutValue>| match v {
        Some(Bool(_)) => 0,
        Some(I64(_) | F64(_)) => 1,
        Some(Str(_)) => 2,
        None => 3,
    };
    match (a, b) {
        (Some(Bool(x)), Some(Bool(y))) => x.cmp(y),
        (Some(I64(x)), Some(I64(y))) => x.cmp(y),
        (Some(F64(x)), Some(F64(y))) => x.total_cmp(y),
        (Some(I64(x)), Some(F64(y))) => (*x as f64).total_cmp(y),
        (Some(F64(x)), Some(I64(y))) => x.total_cmp(&(*y as f64)),
        (Some(Str(x)), Some(Str(y))) => x.cmp(y),
        _ => rank(a).cmp(&rank(b)),
    }
}

pub(crate) fn cmp_attrs(a: &[Option<OutValue>], b: &[Option<OutValue>]) -> Ordering {
    a.iter()
        .zip(b)
        .map(|(x, y)| cmp_value(x.as_ref(), y.as_ref()))
        .find(|o| o.is_ne())
        .unwrap_or(a.len().cmp(&b.len()))
}
