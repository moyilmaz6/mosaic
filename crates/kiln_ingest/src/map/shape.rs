use kiln_core::{
    BASE_LEVEL, Counter, GRID_SHIFT, GRID_STEPS, KeepZoom, Node, Pos, Simplify, along_steps,
};
use kiln_geom::{
    CutScratch, InteriorScratch, KeepRule, KeepScratch, Part, WindingScratch, corner_windings, cut,
    holds_cell, interior_nodes, keep_zooms,
};
use kiln_settings::Limits;

use crate::chunk::{Chunk, FeatDesc, InteriorDesc, PieceDesc, WideDesc};

pub(super) const CELL_SHIFT: u32 = 32 - GRID_SHIFT - BASE_LEVEL as u32;

// Cleaned, oriented rings of a chunk's parts in part order, each closed by repeating its first vertex.
#[derive(Debug, Default)]
pub(crate) struct Raw {
    pub xy: Vec<Pos>,
    pub ends: Vec<u32>,
}

impl Raw {
    pub fn bytes(&self) -> u64 {
        (size_of_val(self.xy.as_slice()) + size_of_val(self.ends.as_slice())) as u64
    }

    #[inline]
    pub fn span(&self, part: u32) -> std::ops::Range<usize> {
        let p = part as usize;
        let start = if p == 0 { 0 } else { self.ends[p - 1] as usize };
        start..self.ends[p] as usize
    }
}

#[derive(Default)]
pub(crate) struct Shaper {
    keep: Vec<KeepZoom>,
    xy: Vec<Pos>,
    index: Vec<u32>,
    stored_keep: Vec<KeepZoom>,
    along: Vec<u32>,
    nodes: Vec<(Node, i8)>,
    keep_scratch: KeepScratch,
    cut: CutScratch,
    interior: InteriorScratch,
    winding: WindingScratch,
    corners: Vec<i8>,
    anchors: Vec<u32>,
    numbers: Vec<u32>,
}

impl Shaper {
    pub(super) fn ring(
        &mut self,
        chunk: &mut Chunk,
        rule: KeepRule,
        xy: &[Pos],
        anchors: &[u32],
        at: [u32; 3],
    ) -> bool {
        self.keep_stored(chunk, rule, xy, anchors, &[], true);
        self.along.clear();
        self.cut_stored(chunk, true, at);
        self.interiors(chunk, at[0], at[1]);
        let n = self.xy.len();
        (0..n).any(|i| {
            let (a, b) = (self.xy[i][0], self.xy[(i + 1) % n][0]);
            a == b && (a == 0 || a == GRID_STEPS)
        })
    }

    // Range starts kept at their own keep-zooms, `starts` ascending become stored numbers; None past u32 along.
    pub fn line(
        &mut self,
        chunk: &mut Chunk,
        rule: KeepRule,
        xy: &[Pos],
        starts: &mut [u32],
        at: [u32; 3],
    ) -> Option<()> {
        self.keep_stored(chunk, rule, xy, &[], starts, false);
        self.along.clear();
        let mut total = 0u32;
        for (i, &p) in self.xy.iter().enumerate() {
            if i > 0 {
                total = total.checked_add(along_steps(self.xy[i - 1], p))?;
            }
            self.along.push(total);
        }
        self.cut_stored(chunk, false, at);
        for s in starts {
            *s = self.index.partition_point(|&i| i < *s) as u32;
        }
        Some(())
    }

    // Vertices present at `store` after the last `line`.
    pub fn stored(&self) -> usize {
        self.xy.len()
    }

    fn keep_stored(
        &mut self,
        chunk: &mut Chunk,
        rule: KeepRule,
        xy: &[Pos],
        anchors: &[u32],
        always: &[u32],
        closed: bool,
    ) {
        self.keep.clear();
        keep_zooms(
            rule,
            xy,
            closed,
            anchors,
            &mut self.keep_scratch,
            &mut self.keep,
        );
        self.xy.clear();
        self.index.clear();
        self.stored_keep.clear();
        let mut always = always.iter().peekable();
        for ((i, &p), &k) in (0u32..).zip(xy).zip(&self.keep) {
            while always.next_if(|&&a| a < i).is_some() {}
            let forced = always.peek() == Some(&&i);
            if k.present(rule.store) || forced {
                self.xy.push(p);
                self.index.push(i);
                self.stored_keep.push(k);
            }
        }
        let counts = &mut chunk.counts;
        counts[Counter::VerticesStored] += self.xy.len() as u64;
        counts[Counter::VerticesNeverKept] += (xy.len() - self.xy.len()) as u64;
    }

    fn cut_stored(&mut self, chunk: &mut Chunk, closed: bool, [local, part, class]: [u32; 3]) {
        let index = if closed {
            &self.index[..]
        } else {
            let n = self.xy.len();
            let from = self.numbers.len() as u32;
            self.numbers.extend(from..n.max(from as usize) as u32);
            &self.numbers[..n]
        };
        cut(
            Part {
                xy: &self.xy,
                index,
                keep: &self.stored_keep,
                along: &self.along,
                closed,
            },
            BASE_LEVEL,
            &mut self.cut,
            &mut chunk.xy,
            &mut chunk.keep,
            &mut chunk.along,
        );
        let counts = &mut chunk.counts;
        let pieces = &self.cut.pieces;
        if pieces.len() > 1 {
            counts[Counter::PiecesCut] += pieces.len() as u64;
        }
        let flags = if pieces.len() == 1 {
            PieceDesc::WHOLE
        } else {
            0
        };
        self.corners.clear();
        if closed {
            corner_windings(
                &self.xy,
                pieces.iter().map(|p| p.cell),
                BASE_LEVEL,
                &mut self.winding,
                &mut self.corners,
            );
        } else {
            self.corners.resize(pieces.len(), 0);
        }
        for (piece, &corner) in pieces.iter().zip(&self.corners) {
            counts[Counter::StaircaseEntries] += u64::from(piece.left + piece.right);
            let (start, end) = (piece.start as usize, piece.end as usize);
            chunk.pieces.push(PieceDesc {
                cell: cell_node(piece.cell).hilbert() as u32,
                local,
                part,
                offset: piece.offset,
                vertex: piece.start,
                count: piece.end - piece.start,
                left: piece.left,
                right: piece.right,
                class: class as u16,
                flags,
                corner,
                bbox: piece_bbox(piece.cell, &chunk.xy[start..end]),
            });
        }
    }

    fn interiors(&mut self, chunk: &mut Chunk, local: u32, part: u32) {
        let Some(&first) = self.xy.first() else {
            return;
        };
        let (lo, hi) = self.xy.iter().fold((first, first), |(lo, hi), p| {
            (
                [lo[0].min(p[0]), lo[1].min(p[1])],
                [hi[0].max(p[0]), hi[1].max(p[1])],
            )
        });
        if !holds_cell(lo, hi, BASE_LEVEL) {
            return;
        }
        self.nodes.clear();
        interior_nodes(
            &self.xy,
            &[self.xy.len() as u32],
            BASE_LEVEL,
            &mut self.interior,
            &mut self.nodes,
        );
        chunk.counts[Counter::InteriorNodes] += self.nodes.len() as u64;
        chunk
            .interiors
            .extend(self.nodes.iter().map(|&(n, winding)| InteriorDesc {
                key: (n.hilbert() << (2 * (BASE_LEVEL - n.z)) << 8) | u64::from(n.z),
                local,
                part,
                winding,
                _0: [0; 7],
            }));
    }
}

// A feature's pieces from `first_piece` on: the LOCAL flag and their counts.
pub(crate) fn finish_pieces(chunk: &mut Chunk, first_piece: usize) {
    let pieces = &mut chunk.pieces[first_piece..];
    if pieces.iter().all(|p| p.cell == pieces[0].cell) {
        pieces.iter_mut().for_each(|p| p.flags |= PieceDesc::LOCAL);
    }
    let counts = &mut chunk.counts;
    counts[Counter::PiecesMapped] += pieces.len() as u64;
    counts[Counter::VerticesMapped] += pieces.iter().map(|p| u64::from(p.count)).sum::<u64>();
}

// A polygon feature's box over every vertex of its pieces from `first_piece` on, recorded unless they are LOCAL.
pub(super) fn record_wide(chunk: &mut Chunk, feature: usize, first_piece: usize) {
    let pieces = &chunk.pieces[first_piece..];
    if pieces
        .first()
        .is_none_or(|p| p.flags & PieceDesc::LOCAL != 0)
    {
        return;
    }
    let (lo, hi) = pieces
        .iter()
        .flat_map(|p| &chunk.xy[p.vertex as usize..(p.vertex + p.count) as usize])
        .fold(([u32::MAX; 2], [0; 2]), |(lo, hi), p| {
            (
                [lo[0].min(p[0]), lo[1].min(p[1])],
                [hi[0].max(p[0]), hi[1].max(p[1])],
            )
        });
    chunk.wide.push(WideDesc {
        feature: feature as u32,
        lo,
        hi,
    });
}

pub(crate) fn keep_rule(limits: &Limits, simplify: Simplify) -> KeepRule {
    KeepRule {
        simplify,
        finest_tol_px: limits.finest_tolerance_px,
        store: KeepZoom::threshold(limits.max_zoom, 1.0),
    }
}

// Anchors where segment tokens change and at `pins` (ascending raw vertices); `keep` per raw vertex.
pub(crate) fn shape_raw(
    rule: KeepRule,
    chunk: &mut Chunk,
    raw: &Raw,
    tokens: &[u64],
    pins: &[u32],
    s: &mut Shaper,
    mut keep: Option<&mut Vec<KeepZoom>>,
) {
    let mut anchors = std::mem::take(&mut s.anchors);
    chunk.xy.reserve(raw.xy.len());
    chunk.keep.reserve(raw.xy.len());
    let (mut junctions, mut bare, mut vertices) = (0, 0, 0);
    for f in 0..chunk.features.len() {
        let FeatDesc {
            local,
            part: first,
            parts,
            class,
            ..
        } = chunk.features[f];
        let first_piece = chunk.pieces.len();
        for p in first..first + parts {
            let part = p - first;
            let span = raw.span(p);
            let n = span.len() - 1;
            let xy = &raw.xy[span.start..span.start + n];
            let t = &tokens[span.start..span.start + n];
            anchors.clear();
            let mut prev = t[n - 1];
            for (i, &cur) in (0u32..).zip(t) {
                if cur != prev {
                    anchors.push(i);
                }
                prev = cur;
            }
            let from = pins.partition_point(|&v| (v as usize) < span.start);
            let to = pins.partition_point(|&v| (v as usize) < span.start + n);
            if from < to {
                anchors.extend(pins[from..to].iter().map(|&v| v - span.start as u32));
                anchors.sort_unstable();
                anchors.dedup();
            }
            junctions += anchors.len() as u64;
            bare += u64::from(anchors.is_empty());
            vertices += n as u64;
            if s.ring(chunk, rule, xy, &anchors, [local, part, u32::from(class)]) {
                chunk.parts[p as usize].keep = KeepZoom::MIN;
            }
            if let Some(keep) = keep.as_deref_mut() {
                keep.extend_from_slice(&s.keep);
                keep.push(s.keep[0]);
            }
        }
        finish_pieces(chunk, first_piece);
        record_wide(chunk, f, first_piece);
    }
    s.anchors = anchors;
    let counts = &mut chunk.counts;
    counts[Counter::SharedJunctions] += junctions;
    counts[Counter::SharedRingsNoJunction] += bare;
    counts[Counter::SharedVertices] += vertices;
    chunk.counts[Counter::ChunkBytes] = chunk.bytes();
}

pub(super) fn cell_node([x, y]: [u32; 2]) -> Node {
    Node {
        z: BASE_LEVEL,
        x,
        y,
    }
}

pub(super) fn piece_bbox([x, y]: [u32; 2], xy: &[Pos]) -> [i16; 4] {
    let centre = |c: u32| (i64::from(c) << CELL_SHIFT) + (1 << (CELL_SHIFT - 1));
    let (cx, cy) = (centre(x), centre(y));
    let (lo, hi) = xy.iter().fold(([u32::MAX; 2], [0; 2]), |(lo, hi), p| {
        (
            [lo[0].min(p[0]), lo[1].min(p[1])],
            [hi[0].max(p[0]), hi[1].max(p[1])],
        )
    });
    let unit = CELL_SHIFT - 14;
    let down = |v: u32, c: i64| (i64::from(v) - c) >> unit;
    let up = |v: u32, c: i64| (i64::from(v) - c + (1 << unit) - 1) >> unit;
    [
        down(lo[0], cx),
        down(lo[1], cy),
        up(hi[0], cx),
        up(hi[1], cy),
    ]
    .map(|v| v.clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i16)
}
