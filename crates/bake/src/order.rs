use std::cmp::Ordering;

use kiln_mlt::OutType;

use crate::attrs::Columns;
use crate::rule::Rule;
use crate::unit::OutFeat;

// Layer order: the sort key (nulls last), tiebreak, id, where the feature is stored, then the unit's own order.
pub(crate) fn layer_order(
    rule: &Rule<'_>,
    feats: &[OutFeat],
    cols: &Columns,
    order: &mut Vec<u32>,
) {
    order.clear();
    order.extend(0..feats.len() as u32);
    let c = cols.sort_column();
    order.sort_unstable_by(|&a, &b| {
        let (fa, fb) = (&feats[a as usize], &feats[b as usize]);
        rule.sort
            .map_or(Ordering::Equal, |ty| {
                cmp_value(ty, cols.get(c, a), cols.get(c, b))
            })
            .then(fa.tiebreak.cmp(&fb.tiebreak))
            .then(fa.id.cmp(&fb.id))
            .then((fa.src, fa.shard, fa.row).cmp(&(fb.src, fb.shard, fb.row)))
            .then(a.cmp(&b))
    });
}

// Ascending values, nulls last; a string's code follows its bytes.
fn cmp_value(ty: OutType, a: Option<u64>, b: Option<u64>) -> Ordering {
    match (a, b) {
        (Some(x), Some(y)) => match ty {
            OutType::Bool | OutType::Str => x.cmp(&y),
            OutType::I64 => (x as i64).cmp(&(y as i64)),
            OutType::F64 | OutType::F32 => f64::from_bits(x).total_cmp(&f64::from_bits(y)),
        },
        (Some(_), None) => Ordering::Less,
        (None, Some(_)) => Ordering::Greater,
        (None, None) => Ordering::Equal,
    }
}
