use std::ops::Range;

use kiln_core::{GridXY, KeepZoom};
use kiln_store::{Batch, Piece};

use crate::LayerZoomRule;

// One piece or interior record of a selected class, keyed so that a sort groups features, then
// world copies and parts, with each part's pieces in offset order (a piece with no inside vertex
// before the piece whose first inside vertex ends its segment).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Entry {
    // Index into rule.select.
    pub ds: u8,
    pub feature: u64,
    pub interior: bool,
    pub copy: i64,
    pub part: u32,
    pub offset: u32,
    pub inside: bool,
    // Index into Batch.pieces, or Batch.interiors for an interior record.
    pub at: u32,
    // Index into Batch.cells.
    pub cell: u32,
}

impl Entry {
    pub fn same_feature(&self, other: &Entry) -> bool {
        (self.ds, self.feature) == (other.ds, other.feature)
    }

    pub fn same_part(&self, other: &Entry) -> bool {
        (self.ds, self.feature, self.interior, self.copy, self.part)
            == (
                other.ds,
                other.feature,
                other.interior,
                other.copy,
                other.part,
            )
    }
}

// The pieces of the rule's classes and every interior record, sorted.
pub(crate) fn entries(rule: &LayerZoomRule, batch: &Batch, copies: &[i64], out: &mut Vec<Entry>) {
    out.clear();
    for (at_cell, (cell, &copy)) in batch.cells.iter().zip(copies).enumerate() {
        let at_cell = at_cell as u32;
        let Some(ds) = rule.select.iter().position(|s| s.ds == cell.ds) else {
            continue;
        };
        let classes = &rule.select[ds].classes;
        for at in cell.pieces.clone() {
            let p = &batch.pieces[at as usize];
            if classes.binary_search(&p.class).is_err() {
                continue;
            }
            out.push(Entry {
                ds: ds as u8,
                feature: p.feature.0,
                interior: false,
                copy,
                part: p.part,
                offset: p.offset,
                inside: inside(p) > 0,
                at,
                cell: at_cell,
            });
        }
        for at in cell.interiors.clone() {
            let r = &batch.interiors[at as usize];
            out.push(Entry {
                ds: ds as u8,
                feature: r.feature.0,
                interior: true,
                copy,
                part: r.part,
                offset: 0,
                inside: false,
                at,
                cell: at_cell,
            });
        }
    }
    out.sort_unstable();
}

fn inside(p: &Piece) -> u32 {
    p.xy.len() as u32 - u32::from(p.left) - u32::from(p.right)
}

// The joined chains of parts: every stored vertex of each chain, and the ones the keep filter kept.
#[derive(Clone, Debug, Default)]
pub(crate) struct Joined {
    pub xy: Vec<GridXY>,
    // Line datasets only: the stroke-vertex index of each vertex.
    pub index: Vec<u32>,
    // Indexes into the chain's own vertices.
    pub kept: Vec<u32>,
    pub chains: Vec<JoinedChain>,
}

#[derive(Clone, Debug)]
pub(crate) struct JoinedChain {
    // Index Joined.xy (keep, index) and Joined.kept.
    pub xy: Range<u32>,
    pub kept: Range<u32>,
    // A whole ring: every piece of the part was read.
    pub closed: bool,
}

impl Joined {
    pub fn clear(&mut self) {
        self.xy.clear();
        self.index.clear();
        self.kept.clear();
        self.chains.clear();
    }

    pub fn kept_xy(&self, c: &JoinedChain) -> impl Iterator<Item = GridXY> + '_ {
        let xy = &self.xy[c.xy.start as usize..c.xy.end as usize];
        self.kept[c.kept.start as usize..c.kept.end as usize]
            .iter()
            .map(move |&k| xy[k as usize])
    }
}

// Appends the chains of one part, read in one world copy: consecutive pieces joined along the part,
// inside vertices with keep <= t, and at each open end the innermost staircase vertex with keep <= t.
pub(crate) fn join_part(batch: &Batch, part: &[Entry], ring: bool, t: KeepZoom, out: &mut Joined) {
    let piece = |i: usize| &batch.pieces[part[i].at as usize];
    let n = part.len();
    let kept = |r: Range<usize>| r.into_iter().find(|&k| batch.keep[k].present(t));
    let kept_back = |r: Range<usize>| r.into_iter().rev().find(|&k| batch.keep[k].present(t));
    // The first kept segment into a piece and the last one out of it, as positions in Batch.xy.
    // A ring's staircase stops where it would wrap into the piece's own run; with no kept vertex
    // in it, the neighbouring kept vertex is the run's own last (or first) kept vertex.
    let head = |p: &Piece| {
        let (s, l, r, e) = bounds(p);
        let before = kept_back(s..l).or_else(|| kept_back(l..r).filter(|_| ring));
        before.zip(kept(l..e))
    };
    let tail = |p: &Piece| {
        let (s, l, r, e) = bounds(p);
        let after = kept(r..e).or_else(|| kept(l..r).filter(|_| ring));
        kept_back(s..r).zip(after)
    };
    let xy = |(a, b): (usize, usize)| (batch.xy[a], batch.xy[b]);
    // links[i]: piece i continues into piece i + 1 (cyclically for a ring) with no kept vertex
    // between them: the last kept segment out of one is the first kept segment into the other.
    let mut links: Vec<bool> = (0..n)
        .map(|i| {
            (ring || i + 1 < n)
                && tail(piece(i))
                    .map(xy)
                    .is_some_and(|t| head(piece((i + 1) % n)).map(xy) == Some(t))
        })
        .collect();
    let any_kept = (0..n).any(|i| {
        let (_, l, r, _) = bounds(piece(i));
        kept(l..r).is_some()
    });
    let single = n == 1 && piece(0).left == 0 && piece(0).right == 0;
    if ring && (single || (any_kept && links.iter().all(|&l| l))) {
        emit(batch, (0..n).map(piece), true, t, out);
        return;
    }
    // A cycle with no kept inside vertex is one kept segment seen from every piece: emit it once.
    if links.iter().all(|&l| l)
        && let Some(last) = links.last_mut()
    {
        *last = false;
    }
    // Chains start after a break; a ring's walk starts after its first break and ends on it.
    let base = if ring {
        links.iter().position(|&l| !l).map_or(0, |b| b + 1)
    } else {
        0
    };
    let mut s = base;
    while s < base + n {
        let mut e = s;
        while e + 1 < base + n && links[e % n] {
            e += 1;
        }
        emit(batch, (s..=e).map(|k| piece(k % n)), false, t, out);
        s = e + 1;
    }
}

// (start, inside start, inside end, end) as positions in Batch.xy.
fn bounds(p: &Piece) -> (usize, usize, usize, usize) {
    let (s, e) = (p.xy.start as usize, p.xy.end as usize);
    (s, s + usize::from(p.left), e - usize::from(p.right), e)
}

fn emit<'a>(
    batch: &Batch,
    pieces: impl Iterator<Item = &'a Piece>,
    closed: bool,
    t: KeepZoom,
    out: &mut Joined,
) {
    let x0 = out.xy.len();
    let k0 = out.kept.len();
    let mut first = true;
    let mut last = None;
    for p in pieces {
        let (s, e) = (p.xy.start as usize, p.xy.end as usize);
        let (l, r) = (s + usize::from(p.left), e - usize::from(p.right));
        if first && !closed {
            push(batch, s..l, out);
            // Innermost first: the left staircase ends next to the inside run.
            if let Some(k) = (s..l).rev().find(|&k| batch.keep[k].present(t)) {
                out.kept.push((k - s) as u32);
            }
        }
        first = false;
        let base = out.xy.len();
        push(batch, l..r, out);
        out.kept.extend(
            (l..r)
                .filter(|&k| batch.keep[k].present(t))
                .map(|k| (base - x0 + k - l) as u32),
        );
        last = Some(p);
    }
    if let Some(p) = last.filter(|_| !closed) {
        let (e, r) = (p.xy.end as usize, p.xy.end as usize - usize::from(p.right));
        let base = out.xy.len();
        push(batch, r..e, out);
        if let Some(k) = (r..e).find(|&k| batch.keep[k].present(t)) {
            out.kept.push((base - x0 + k - r) as u32);
        }
    }
    out.chains.push(JoinedChain {
        xy: x0 as u32..out.xy.len() as u32,
        kept: k0 as u32..out.kept.len() as u32,
        closed,
    });
}

fn push(batch: &Batch, r: Range<usize>, out: &mut Joined) {
    out.xy.extend_from_slice(&batch.xy[r.clone()]);
    if let Some(index) = batch.index.get(r) {
        out.index.extend_from_slice(index);
    }
}
