use std::cmp::Ordering;

use kiln_mlt::OutType;

use crate::attrs::Columns;
use crate::rule::{Rule, SortKey};
use crate::unit::OutFeat;

// Layer order: the layer's sort_by ("$class_order" or an output attribute, nulls last), then
// tiebreak, then id, then where the feature is stored, then the unit's own order (a stroke's spans).
pub(crate) fn layer_order(
    rule: &Rule<'_>,
    feats: &[OutFeat],
    cols: &Columns,
    order: &mut Vec<u32>,
) {
    order.clear();
    order.extend(0..feats.len() as u32);
    order.sort_unstable_by(|&a, &b| {
        let (fa, fb) = (&feats[a as usize], &feats[b as usize]);
        rule.sort_by
            .iter()
            .map(|key| match *key {
                SortKey::ClassOrder => fa.class.cmp(&fb.class),
                SortKey::Attr(i) => cmp_value(rule.attrs[i].ty, cols.get(i, a), cols.get(i, b)),
            })
            .find(|o| o.is_ne())
            .unwrap_or(Ordering::Equal)
            .then(fa.tiebreak.cmp(&fb.tiebreak))
            .then(fa.id.cmp(&fb.id))
            .then((fa.src, fa.shard, fa.row).cmp(&(fb.src, fb.shard, fb.row)))
            .then(a.cmp(&b))
    });
}

// Values ascending, nulls last; a string's code follows its bytes.
fn cmp_value(ty: OutType, a: Option<u64>, b: Option<u64>) -> Ordering {
    match (a, b) {
        (Some(x), Some(y)) => match ty {
            OutType::Bool | OutType::Str => x.cmp(&y),
            OutType::I64 => (x as i64).cmp(&(y as i64)),
            OutType::F64 => f64::from_bits(x).total_cmp(&f64::from_bits(y)),
        },
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}
