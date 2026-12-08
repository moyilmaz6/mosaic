use crate::unit::OutFeat;

// Layer order: tiebreak, id, where the feature is stored, then the unit's own order.
pub(crate) fn layer_order(feats: &[OutFeat], order: &mut Vec<u32>) {
    order.clear();
    order.extend(0..feats.len() as u32);
    order.sort_unstable_by(|&a, &b| {
        let (fa, fb) = (&feats[a as usize], &feats[b as usize]);
        fa.tiebreak
            .cmp(&fb.tiebreak)
            .then(fa.id.cmp(&fb.id))
            .then((fa.src, fa.shard, fa.row).cmp(&(fb.src, fb.shard, fb.row)))
            .then(a.cmp(&b))
    });
}
