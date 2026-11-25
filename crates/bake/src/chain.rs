use kiln_core::{GridXY, KeepZoom, Pos};
use kiln_geom::{Chain, Chains};

// One stored piece in a unit's frame: its vertices, of which the first `left` and the last `right`
// are staircase vertices outside its cell; its first inside vertex is part vertex `offset`.
#[derive(Clone, Copy)]
pub(crate) struct PieceRef<'s> {
    pub xy: &'s [Pos],
    pub keep: &'s [KeepZoom],
    pub left: usize,
    pub right: usize,
    pub offset: u32,
    // Frame grid = stored position + offset.
    pub ox: i64,
    pub oy: i64,
}

impl PieceRef<'_> {
    #[inline]
    pub fn at(&self, i: usize) -> GridXY {
        let [x, y] = self.xy[i];
        GridXY {
            x: (i64::from(x) + self.ox) as i32,
            y: (i64::from(y) + self.oy) as i32,
        }
    }

    // (start, inside start, inside end, end).
    pub fn bounds(&self) -> (usize, usize, usize, usize) {
        let e = self.xy.len();
        (0, self.left, e - self.right, e)
    }

    fn kept(&self, r: std::ops::Range<usize>, t: KeepZoom) -> Option<usize> {
        r.into_iter().find(|&k| self.keep[k].present(t))
    }

    fn kept_back(&self, r: std::ops::Range<usize>, t: KeepZoom) -> Option<usize> {
        r.into_iter().rev().find(|&k| self.keep[k].present(t))
    }

    // The first kept segment into the piece. A ring's staircase stops where it would wrap into the
    // piece's own run; with no kept vertex in it, the neighbour is the run's own last kept vertex.
    fn head(&self, ring: bool, t: KeepZoom) -> Option<(GridXY, GridXY)> {
        let (s, l, r, e) = self.bounds();
        let before = self
            .kept_back(s..l, t)
            .or_else(|| self.kept_back(l..r, t).filter(|_| ring));
        before
            .zip(self.kept(l..e, t))
            .map(|(a, b)| (self.at(a), self.at(b)))
    }

    // The last kept segment out of the piece.
    fn tail(&self, ring: bool, t: KeepZoom) -> Option<(GridXY, GridXY)> {
        let (s, l, r, e) = self.bounds();
        let after = self
            .kept(r..e, t)
            .or_else(|| self.kept(l..r, t).filter(|_| ring));
        self.kept_back(s..r, t)
            .zip(after)
            .map(|(a, b)| (self.at(a), self.at(b)))
    }
}

// Appends the kept chains of one part read in one world copy, its pieces in part order: consecutive
// pieces joined along the part, inside vertices with keep <= t, and at each open end the innermost
// staircase vertex with keep <= t. `index` gets each vertex's part-vertex index, a staircase end's
// being just outside its piece's inside run; `pins` whether each vertex is a fixed pin (keep MIN).
#[expect(clippy::too_many_arguments)]
pub(crate) fn join_part<'s>(
    n: usize,
    piece: impl Fn(usize) -> PieceRef<'s>,
    ring: bool,
    t: KeepZoom,
    links: &mut Vec<bool>,
    out: &mut Chains,
    mut index: Option<&mut Vec<u32>>,
    mut pins: Option<&mut Vec<bool>>,
) {
    // links[i]: piece i continues into piece i + 1 (cyclically for a ring) with no kept vertex
    // between them: the last kept segment out of one is the first kept segment into the other.
    links.clear();
    links.extend((0..n).map(|i| {
        (ring || i + 1 < n)
            && piece(i)
                .tail(ring, t)
                .is_some_and(|tl| piece((i + 1) % n).head(ring, t) == Some(tl))
    }));
    let any_kept = (0..n).any(|i| {
        let p = piece(i);
        let (_, l, r, _) = p.bounds();
        p.kept(l..r, t).is_some()
    });
    let single = n == 1 && piece(0).left == 0 && piece(0).right == 0;
    if ring && (single || (any_kept && links.iter().all(|&l| l))) {
        emit((0..n).map(&piece), true, t, out, index, pins);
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
        let (ix, pn) = (index.as_deref_mut(), pins.as_deref_mut());
        emit((s..=e).map(|k| piece(k % n)), false, t, out, ix, pn);
        s = e + 1;
    }
}

fn emit<'s>(
    pieces: impl Iterator<Item = PieceRef<'s>>,
    closed: bool,
    t: KeepZoom,
    out: &mut Chains,
    mut index: Option<&mut Vec<u32>>,
    mut pins: Option<&mut Vec<bool>>,
) {
    let x0 = out.xy.len() as u32;
    let mut push = |p: &PieceRef<'_>, k: usize, ix: u32| {
        out.xy.push(p.at(k));
        if let Some(index) = index.as_deref_mut() {
            index.push(ix);
        }
        if let Some(pins) = pins.as_deref_mut() {
            pins.push(p.keep[k] == KeepZoom::MIN);
        }
    };
    let mut first = true;
    let mut last = None;
    for p in pieces {
        let (s, l, r, _) = p.bounds();
        if first && !closed {
            // Innermost first: the left staircase ends next to the inside run.
            if let Some(k) = p.kept_back(s..l, t) {
                push(&p, k, p.offset.saturating_sub(1));
            }
        }
        first = false;
        for k in (l..r).filter(|&k| p.keep[k].present(t)) {
            push(&p, k, p.offset + (k - l) as u32);
        }
        last = Some(p);
    }
    if let Some(p) = last.filter(|_| !closed) {
        let (_, l, r, e) = p.bounds();
        if let Some(k) = p.kept(r..e, t) {
            push(&p, k, p.offset + (r - l) as u32);
        }
    }
    out.chains.push(Chain {
        xy: x0..out.xy.len() as u32,
        closed,
    });
}
