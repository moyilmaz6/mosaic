use kiln_core::{Frame, GRID_SHIFT, GridRect, KeepZoom};
use kiln_store::CellView;

use super::At;
use crate::chain::PieceRef;
use crate::window::{CELL_SHIFT, CELLS};

const CELL_STEPS: u32 = CELL_SHIFT - GRID_SHIFT;

// 2 grid steps per unit from the cell centre: `meets` is conservative, `inside` exact.
pub(crate) struct Probe {
    // A box meets the square when its max x, min x, max y, min y are >=, <=, >=, <= these.
    meet: [i16; 4],
    inside: [i32; 4],
    // Added to a stored position of the cell, it is in frame grid steps.
    pub(crate) ox: i64,
    pub(crate) oy: i64,
    pub(super) rect: GridRect,
}

impl Probe {
    pub(super) fn new(at: &At<'_>, x: i64, y: u32) -> Probe {
        Probe::at(at.frame, at.square, x, y)
    }

    // Cell (x, y) against `square` in the grid steps of `frame`.
    pub(crate) fn at(frame: Frame, square: GridRect, x: i64, y: u32) -> Probe {
        let (ox, oy) = cell_offset(frame, x);
        let gx = (x.rem_euclid(CELLS) << CELL_STEPS) + ox;
        let gy = (i64::from(y) << CELL_STEPS) + oy;
        let half = 1i64 << (CELL_STEPS - 1);
        let (cx, cy) = (gx + half, gy + half);
        let sq = square;
        let lo = |s: i32, c: i64| (i64::from(s) - c).div_euclid(2);
        let hi = |s: i32, c: i64| (i64::from(s) - c + 1).div_euclid(2);
        let (min, max) = (i64::from(i16::MIN), i64::from(i16::MAX));
        let b = [
            lo(sq.min_x, cx),
            hi(sq.max_x, cx),
            lo(sq.min_y, cy),
            hi(sq.max_y, cy),
        ];
        let meet = [b[0] + 1, b[1] - 1, b[2] + 1, b[3] - 1].map(|v| v.clamp(min, max) as i16);
        let inside = b.map(|v| v.clamp(min, max) as i32);
        let size = 1i64 << CELL_STEPS;
        Probe {
            meet,
            inside,
            ox,
            oy,
            rect: GridRect {
                min_x: gx as i32,
                min_y: gy as i32,
                max_x: (gx + size) as i32,
                max_y: (gy + size) as i32,
            },
        }
    }

    // For lines: a box touching a min edge of the square meets it (a stretch along a min edge is inside, `clip_lines`).
    pub(crate) fn with_min_edges(mut self) -> Probe {
        self.meet[0] = self.meet[0].saturating_sub(1);
        self.meet[2] = self.meet[2].saturating_sub(1);
        self
    }

    // The piece box shares area with the open square, or may.
    #[inline]
    pub(crate) fn meets(&self, b: [i16; 4]) -> bool {
        let m = &self.meet;
        (b[2] >= m[0]) & (b[0] <= m[1]) & (b[3] >= m[2]) & (b[1] <= m[3])
    }

    #[inline]
    pub(super) fn mask(&self, bbox: &[[i16; 4]], keep: &[KeepZoom], t: KeepZoom) -> u64 {
        bbox.iter()
            .zip(keep)
            .enumerate()
            .fold(0, |m, (i, (&b, &k))| {
                m | u64::from(k.present(t) & self.meets(b)) << i
            })
    }

    #[inline]
    pub(super) fn inside(&self, b: [i16; 4]) -> bool {
        let m = &self.inside;
        i32::from(b[0]) > m[0]
            && i32::from(b[2]) < m[1]
            && i32::from(b[1]) > m[2]
            && i32::from(b[3]) < m[3]
    }

    pub(crate) fn piece<'s>(&self, cell: &CellView<'s>, k: usize) -> PieceRef<'s> {
        let v = cell.vertices(k);
        let p = &cell.pieces[k];
        PieceRef {
            xy: &cell.xy[v.clone()],
            keep: &cell.keep[v.clone()],
            along: cell.along.get(v).unwrap_or(&[]),
            left: usize::from(p.left),
            right: usize::from(p.right),
            offset: p.offset,
            ox: self.ox,
            oy: self.oy,
        }
    }
}

// Added to a stored position of a cell in unwrapped column x, it is in the grid steps of `frame`.
#[inline]
pub(crate) fn cell_offset(frame: Frame, x: i64) -> (i64, i64) {
    copy_offset(frame, x.div_euclid(CELLS))
}

#[inline]
pub(super) fn copy_offset(frame: Frame, copy: i64) -> (i64, i64) {
    (
        (copy << (32 - GRID_SHIFT)) - (frame.x >> GRID_SHIFT),
        -(frame.y >> GRID_SHIFT),
    )
}
