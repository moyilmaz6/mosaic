use kiln_core::{GridXY, KeepZoom, Pos};
use kiln_geom::{Chain, Chains, TileSquare};

// One stored piece in a unit's frame: its vertices, of which the first `left` and the last `right`
// are staircase vertices outside its cell; its first inside vertex is part vertex `offset`. `along`
// is parallel to `xy` for a line, empty for a ring.
#[derive(Clone, Copy)]
pub(crate) struct PieceRef<'s> {
    pub xy: &'s [Pos],
    pub keep: &'s [KeepZoom],
    pub along: &'s [u32],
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

    pub fn segments(self, ring: bool) -> impl Iterator<Item = (GridXY, GridXY)> {
        let (_, l, r, e) = self.bounds();
        let (lo, hi) = if ring && l == 0 && r == e {
            (0, e)
        } else {
            (
                l.saturating_sub(1),
                if r < e { r } else { e.saturating_sub(1) },
            )
        };
        (lo..hi).map(move |k| (self.at(k), self.at((k + 1) % e)))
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

pub(crate) fn join_part<'s>(
    n: usize,
    piece: impl Fn(usize) -> PieceRef<'s>,
    ring: bool,
    t: KeepZoom,
    links: &mut Vec<bool>,
    out: &mut Chains,
    mut vertex: impl FnMut(u32, KeepZoom, u32),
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
        emit((0..n).map(&piece), true, t, out, vertex);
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
        emit((s..=e).map(|k| piece(k % n)), false, t, out, &mut vertex);
        s = e + 1;
    }
}

fn emit<'s>(
    pieces: impl Iterator<Item = PieceRef<'s>>,
    closed: bool,
    t: KeepZoom,
    out: &mut Chains,
    mut vertex: impl FnMut(u32, KeepZoom, u32),
) {
    let x0 = out.xy.len() as u32;
    let mut push = |p: &PieceRef<'_>, k: usize, ix: u32| {
        out.xy.push(p.at(k));
        vertex(ix, p.keep[k], p.along.get(k).copied().unwrap_or(0));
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

#[derive(Default)]
pub(crate) struct PartScratch {
    links: Vec<bool>,
    run: Vec<(GridXY, KeepZoom)>,
    pub(crate) on: Vec<(u8, GridXY, GridXY, bool)>,
}

#[expect(clippy::too_many_arguments)]
pub(crate) fn tile_part<'s>(
    n: usize,
    piece: impl Fn(usize) -> PieceRef<'s>,
    ring: bool,
    square: &TileSquare,
    t: KeepZoom,
    s: &mut PartScratch,
    out: &mut Chains,
    pin: impl FnMut(bool, KeepZoom),
) {
    let PartScratch { links, run, on } = s;
    let all = KeepZoom::MAX;
    links.clear();
    links.extend((0..n).map(|i| {
        (ring || i + 1 < n)
            && piece(i)
                .tail(ring, all)
                .is_some_and(|tl| piece((i + 1) % n).head(ring, all) == Some(tl))
    }));
    let inside = (0..n).any(|i| {
        let (_, l, r, _) = piece(i).bounds();
        l < r
    });
    let single = n == 1 && piece(0).left == 0 && piece(0).right == 0;
    let mut e = Emit {
        sq: square,
        t,
        out,
        pin,
        on,
        start: 0,
        last: None,
        lines: 0,
        far: [None; 4],
    };
    let push = |run: &mut Vec<(GridXY, KeepZoom)>, p: &PieceRef<'_>, k: usize| {
        run.push((p.at(k), p.keep[k]));
    };
    run.clear();
    if ring && (single || (inside && links.iter().all(|&l| l))) {
        for i in 0..n {
            let p = piece(i);
            let (_, l, r, _) = p.bounds();
            for k in l..r {
                push(run, &p, k);
            }
        }
        e.cycle(run);
        return;
    }
    if links.iter().all(|&l| l)
        && let Some(last) = links.last_mut()
    {
        *last = false;
    }
    let base = if ring {
        links.iter().position(|&l| !l).map_or(0, |b| b + 1)
    } else {
        0
    };
    let mut first = base;
    while first < base + n {
        let mut last = first;
        while last + 1 < base + n && links[last % n] {
            last += 1;
        }
        run.clear();
        let p = piece(first % n);
        let (s0, l, _, _) = p.bounds();
        if let Some(k) = p.kept_back(s0..l, all) {
            push(run, &p, k);
        }
        for i in first..=last {
            let p = piece(i % n);
            let (_, l, r, _) = p.bounds();
            for k in l..r {
                push(run, &p, k);
            }
        }
        let p = piece(last % n);
        let (_, _, r, end) = p.bounds();
        if let Some(k) = p.kept(r..end, all) {
            push(run, &p, k);
        }
        e.path(run, 0, run.len().saturating_sub(1));
        first = last + 1;
    }
}

struct Emit<'a, P> {
    sq: &'a TileSquare,
    t: KeepZoom,
    out: &'a mut Chains,
    pin: P,
    on: &'a mut Vec<(u8, GridXY, GridXY, bool)>,
    start: usize,
    last: Option<GridXY>,
    lines: u8,
    far: [Option<(i64, GridXY)>; 4],
}

impl<P: FnMut(bool, KeepZoom)> Emit<'_, P> {
    fn cycle(&mut self, run: &[(GridXY, KeepZoom)]) {
        let n = run.len();
        let outside = (0..n).find(|&i| {
            let (a, b) = (run[i].0, run[(i + 1) % n].0);
            a != b && self.sq.segment(a, b).is_none_or(|s| s.leaves)
        });
        if let Some(j) = outside {
            self.path(run, j + 1, n);
            return;
        }
        let Some(k0) = (0..n).find(|&k| self.shown(run[k])) else {
            return;
        };
        let first = run[k0].0;
        let last = (1..n)
            .rev()
            .find(|&i| {
                let v = run[(k0 + i) % n];
                v.0 != first && self.shown(v)
            })
            .unwrap_or(0);
        self.begin();
        self.put(first, run[k0].1);
        for i in 1..n {
            let v = run[(k0 + i) % n];
            if self.shown(v) {
                if i <= last {
                    self.put(v.0, v.1);
                }
            } else {
                self.skip(v.0);
            }
        }
        self.end(true);
    }

    fn shown(&self, (p, keep): (GridXY, KeepZoom)) -> bool {
        keep.present(self.t) || self.sq.edge_lines(p) != 0
    }

    fn path(&mut self, run: &[(GridXY, KeepZoom)], from: usize, count: usize) {
        let n = run.len();
        let mut open = false;
        for i in from..from + count {
            let ((a, keep_a), (b, keep_b)) = (run[i % n], run[(i + 1) % n]);
            if a == b {
                continue;
            }
            let Some(span) = self.sq.segment(a, b) else {
                self.on.extend(self.sq.along(a, b));
                if open {
                    self.end(false);
                    open = false;
                }
                continue;
            };
            if !open {
                self.begin();
                let keep = if span.enters { KeepZoom::MAX } else { keep_a };
                self.put(span.start, keep);
                open = true;
            }
            if span.leaves {
                self.put(span.end, KeepZoom::MAX);
                self.end(false);
                open = false;
            } else if self.shown((b, keep_b)) {
                self.put(b, keep_b);
            } else {
                self.skip(b);
            }
        }
        if open {
            self.end(false);
        }
    }

    fn begin(&mut self) {
        self.start = self.out.xy.len();
        self.last = None;
        self.far = [None; 4];
    }

    fn put(&mut self, p: GridXY, keep: KeepZoom) {
        let lines = self.sq.edge_lines(p);
        if let Some(last) = self.last {
            if last == p {
                return;
            }
            self.farthest(lines);
        }
        self.out.xy.push(p);
        (self.pin)(lines != 0, keep);
        self.last = Some(p);
        self.lines = lines;
        self.far = [None; 4];
    }

    fn farthest(&mut self, lines: u8) {
        let common = self.lines & lines;
        if common == 0 {
            return;
        }
        if let Some((_, f)) = self.far[common.trailing_zeros() as usize] {
            self.out.xy.push(f);
            (self.pin)(true, KeepZoom::MAX);
        }
    }

    fn skip(&mut self, p: GridXY) {
        let mut lines = self.lines;
        while lines != 0 {
            let bit = lines.isolate_lowest_one();
            lines &= lines - 1;
            let d = self.sq.depth(p, bit);
            let slot = &mut self.far[bit.trailing_zeros() as usize];
            if slot.is_none_or(|(best, _)| d > best) {
                *slot = Some((d, p));
            }
        }
    }

    fn end(&mut self, closed: bool) {
        if closed
            && let Some(&first) = self.out.xy.get(self.start)
            && self.last != Some(first)
        {
            self.farthest(self.sq.edge_lines(first));
        }
        self.out.chains.push(Chain {
            xy: self.start as u32..self.out.xy.len() as u32,
            closed,
        });
        self.last = None;
    }
}
