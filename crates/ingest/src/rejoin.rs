// Strokes across join cells: the stroke ends on join cell borders of all of a dataset's line shards paired, every
// chain of strokes given one head (summed length, smallest id), and the written shards patched in place.

use std::collections::BTreeMap;

use kiln_core::{DatasetId, Pos};
use kiln_store::{Head, StoreBuilder};
use rayon::prelude::*;

use crate::strokes::{LineShard, NONE, pair_group, straightness};
use crate::{Result, check};

// class: the stable class hash; at: the stored grid point; line, part: the source line's id (high word first) and
// part; away: from the end's vertex to its neighbour; end: bit 0 the end of its terminal line (0 first vertex, 1
// last), bit 1 a cut end rather than a real end; shard, row: its feature; length_m, id, tiebreak: that feature's head.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct CutEnd {
    pub class: u64,
    pub at: Pos,
    pub line: [u64; 2],
    pub part: u32,
    pub away: [i32; 2],
    pub end: u8,
    pub shard: u32,
    pub row: u32,
    pub length_m: f64,
    pub id: [u64; 2],
    pub tiebreak: u64,
}

impl CutEnd {
    pub(crate) const CUT: u8 = 2;

    fn order(&self) -> (u64, Pos, [u64; 2], u32, u8, u32, u32) {
        (
            self.class, self.at, self.line, self.part, self.end, self.shard, self.row,
        )
    }

    fn head(&self) -> Head {
        Head {
            id: self.id,
            tiebreak: self.tiebreak,
            fact: self.length_m,
        }
    }
}

// Per shard, (row, class hash, old head, new head) of every stroke whose head changes.
#[derive(Default)]
pub(crate) struct Rejoined {
    pub patches: BTreeMap<u32, Vec<(u32, u64, Head, Head)>>,
    pub rejoined: u64,
    pub unpaired: u64,
}

// Pairs the ends at each (class, point): first a cut part's two halves, then the rest as in a cell; each chain of
// two or more strokes then takes the summed length and the head of its member with the smallest (id, tiebreak).
pub(crate) fn rejoin(ends: &mut [CutEnd], cos_limit: f64) -> Rejoined {
    ends.sort_unstable_by_key(CutEnd::order);
    let mut features: Vec<(u32, u32)> = ends.iter().map(|e| (e.shard, e.row)).collect();
    features.sort_unstable();
    features.dedup();
    let index = |e: &CutEnd| {
        features
            .binary_search(&(e.shard, e.row))
            .expect("every end's feature is listed")
    };
    let mut parent: Vec<usize> = (0..features.len()).collect();
    let find = |parent: &mut [usize], mut x: usize| {
        while parent[x] != x {
            parent[x] = parent[parent[x]];
            x = parent[x];
        }
        x
    };
    let mut union = |a: &CutEnd, b: &CutEnd| {
        let (a, b) = (find(&mut parent, index(a)), find(&mut parent, index(b)));
        parent[a.max(b)] = a.min(b);
    };
    let mut out = Rejoined::default();
    let (mut paired, mut rest, mut pairs, mut mate) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for group in ends.chunk_by(|a, b| (a.class, a.at) == (b.class, b.at)) {
        paired.clear();
        paired.resize(group.len(), false);
        let mut i = 0;
        while i < group.len() {
            let line = (group[i].line, group[i].part);
            let same = group[i..]
                .iter()
                .take_while(|e| (e.line, e.part) == line)
                .count();
            let mut cuts = (i..i + same).filter(|&k| group[k].end & CutEnd::CUT != 0);
            while let (Some(a), Some(b)) = (cuts.next(), cuts.next()) {
                union(&group[a], &group[b]);
                (paired[a], paired[b]) = (true, true);
            }
            i += same;
        }
        rest.clear();
        rest.extend((0..group.len()).filter(|&i| !paired[i]));
        let cos = |i: usize, j: usize| straightness(group[rest[i]].away, group[rest[j]].away);
        pair_group(rest.len(), cos, cos_limit, &mut pairs, &mut mate);
        for (i, &m) in mate.iter().enumerate() {
            if m == NONE {
                out.unpaired += 1;
            } else if i < m as usize {
                union(&group[rest[i]], &group[rest[m as usize]]);
            }
        }
    }
    let n = features.len();
    let mut heads = vec![(0, Head::default()); n];
    for e in ends.iter() {
        heads[index(e)] = (e.class, e.head());
    }
    let roots: Vec<usize> = (0..n).map(|f| find(&mut parent, f)).collect();
    let (mut length, mut members, mut best) = (vec![0.0; n], vec![0u32; n], vec![0usize; n]);
    let rank = |f: usize| {
        let h = &heads[f].1;
        (h.id[1], h.id[0], h.tiebreak, features[f])
    };
    for f in 0..n {
        let r = roots[f];
        length[r] += heads[f].1.fact;
        if members[r] == 0 || rank(f) < rank(best[r]) {
            best[r] = f;
        }
        members[r] += 1;
    }
    for f in 0..n {
        let r = roots[f];
        if members[r] < 2 {
            continue;
        }
        let (class, old) = heads[f];
        let head = heads[best[r]].1;
        let new = Head {
            id: head.id,
            tiebreak: head.tiebreak,
            fact: length[r],
        };
        let (shard, row) = features[f];
        out.patches
            .entry(shard)
            .or_default()
            .push((row, class, old, new));
        out.rejoined += 1;
    }
    out
}

// The patched shards rewritten in parallel: per shard its index, new base hash and the change of its check.
pub(crate) fn patch(
    builder: &StoreBuilder,
    ds: DatasetId,
    shards: &[LineShard],
    r: &Rejoined,
) -> Result<Vec<(u32, u128, u128)>> {
    r.patches
        .par_iter()
        .map(|(&shard, rows)| {
            let name = &shards[shard as usize].name;
            let heads: Vec<(u32, Head)> = rows.iter().map(|&(row, .., new)| (row, new)).collect();
            let base = builder.patch_heads(ds, name, &heads)?;
            let key = check::shard_hash(name);
            let delta = rows
                .iter()
                .map(|&(row, class, old, new)| check::head_delta(key, row, class, old, new))
                .fold(0, u128::wrapping_add);
            Ok((shard, base, delta))
        })
        .collect()
}
