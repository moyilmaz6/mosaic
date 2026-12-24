use kiln_core::{GridRect, GridXY};

use crate::{Chains, Rings};

mod line;
mod square;
mod trace;

pub use line::{Span, TileSquare, clip_line, split_cells};
use square::{Bounds, Square};
use trace::Scratch;

// One thread's buffers for `clip_close`; nothing in them outlives a call but capacity.
#[derive(Default)]
pub struct ClipScratch {
    kept: Scratch,
}

// `w` is the winding just inside the north-west corner; true when only `union` resolves it.
pub fn clip_close(
    kept: &Chains,
    rect: GridRect,
    w: i32,
    s: &mut ClipScratch,
    out: &mut Rings,
) -> bool {
    close_in(kept, Square::new(rect), w, s, out)
}

pub(crate) fn clip_cell(
    kept: &Chains,
    cell: GridRect,
    tile: GridRect,
    w: i32,
    s: &mut ClipScratch,
    out: &mut Rings,
) -> bool {
    let mut sq = Square::new(cell);
    sq.keep = Some(Bounds::of(tile));
    close_in(kept, sq, w, s, out)
}

fn close_in(kept: &Chains, sq: Square, w: i32, s: &mut ClipScratch, out: &mut Rings) -> bool {
    let k = &mut s.kept;
    k.region(&kept.xy, &kept.chains, &sq);
    k.order(&sq);
    if k.counted(w) {
        if k.frags.is_empty() {
            if w == 1 {
                k.square(&sq);
            }
        } else {
            k.link(&sq);
        }
        if !k.turned && k.emit(out) {
            return false;
        }
        k.emit_signed(out);
        return true;
    }
    if k.frags.is_empty() && k.cands.is_empty() {
        if w > 0 {
            k.square(&sq);
        }
        k.emit(out);
        return false;
    }
    k.closures(&sq, w);
    k.emit_signed(out);
    true
}

fn push_new(xy: &mut Vec<GridXY>, p: GridXY) {
    if xy.last() != Some(&p) {
        xy.push(p);
    }
}

fn extend_ring(xy: &mut Vec<GridXY>, start: usize, pts: &[GridXY]) {
    for &p in pts {
        if xy.len() == start || xy.last() != Some(&p) {
            xy.push(p);
        }
    }
}

fn first_entry(xy: &[GridXY], sq: &Square) -> Option<usize> {
    let n = xy.len();
    let mut prev = sq.inside(xy[n - 1], xy[0]).is_some();
    for i in 0..n {
        let cur = sq.inside(xy[i], xy[(i + 1) % n]);
        if cur.is_some_and(|c| c.enter.is_some() || !prev) {
            return Some(i);
        }
        prev = cur.is_some();
    }
    None
}

#[cfg(test)]
mod tests {
    use std::ops::Range;

    use super::*;
    use crate::Chain;

    fn at(x: i32, y: i32) -> GridXY {
        GridXY { x, y }
    }

    fn filled(input: &Chains, rect: GridRect) -> bool {
        let mut out = Rings::default();
        let segments = input.chains.iter().flat_map(|c| {
            let xy = &input.xy[c.xy.start as usize..c.xy.end as usize];
            (0..xy.len()).map(move |i| (xy[i], xy[(i + 1) % xy.len()]))
        });
        let corner = at(rect.min_x, rect.min_y);
        let w = crate::winding_at(corner, segments);
        clip_close(input, rect, w, &mut ClipScratch::default(), &mut out);
        match out.polygons.len() {
            0 => false,
            1 => {
                assert_eq!(out.rings.len(), 1);
                assert_eq!(out.xy.len(), 4, "the square itself");
                true
            }
            n => panic!("{n} polygons"),
        }
    }

    #[test]
    fn clip_close_fills_corner_events_as_winding_at_says() {
        let mut seed: u64 = 0x2545_f491_4f6c_dd1d;
        let mut rng = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let rect = GridRect {
            min_x: 4,
            min_y: 4,
            max_x: 12,
            max_y: 12,
        };
        let mut s = ClipScratch::default();
        let mut out = Rings::default();
        for _ in 0..20_000 {
            let mut input = Chains::default();
            for _ in 0..1 + rng() % 3 {
                let start = input.xy.len();
                let mut p = at(4 * (rng() % 5) as i32, 4 * (rng() % 5) as i32);
                let first = p;
                let mut ring = Vec::new();
                for _ in 0..2 + rng() % 6 {
                    ring.push(p);
                    let (dx, dy) = ((rng() % 3) as i32 - 1, (rng() % 3) as i32 - 1);
                    let k = 2 * (1 + (rng() % 4) as i32);
                    let q = at(p.x + k * dx, p.y + k * dy);
                    if (0..=16).contains(&q.x) && (0..=16).contains(&q.y) {
                        p = q;
                    }
                }
                ring.extend([p, at(first.x, p.y)]);
                ring.dedup();
                while ring.len() > 1 && ring.last() == ring.first() {
                    ring.pop();
                }
                if ring.len() < 3 {
                    continue;
                }
                input.xy.extend(ring);
                input.chains.push(Chain {
                    xy: start as u32..input.xy.len() as u32,
                    closed: true,
                });
            }
            let segments = |xy: &[GridXY], rings: &[Range<u32>]| {
                rings
                    .iter()
                    .flat_map(|r| {
                        let ring = &xy[r.start as usize..r.end as usize];
                        (0..ring.len()).map(|i| (ring[i], ring[(i + 1) % ring.len()]))
                    })
                    .collect::<Vec<_>>()
            };
            let chains: Vec<Range<u32>> = input.chains.iter().map(|c| c.xy.clone()).collect();
            let given = segments(&input.xy, &chains);
            let w = crate::winding_at(at(rect.min_x, rect.min_y), given.iter().copied());
            out.clear();
            clip_close(&input, rect, w, &mut s, &mut out);
            let made = segments(&out.xy, &out.rings);
            for y in rect.min_y..rect.max_y {
                for x in rect.min_x..rect.max_x {
                    let p = at(x, y);
                    assert_eq!(
                        crate::winding_at(p, given.iter().copied()) > 0,
                        crate::winding_at(p, made.iter().copied()) > 0,
                        "{input:?} at {p:?}: {out:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_square_nothing_crosses_follows_the_stored_winding() {
        let outer = [at(0, 0), at(100, 0), at(100, 100), at(0, 100)];
        let hole = [at(30, 30), at(30, 70), at(70, 70), at(70, 30)];
        let input = Chains {
            xy: [outer, hole].concat(),
            chains: vec![
                Chain {
                    xy: 0..4,
                    closed: true,
                },
                Chain {
                    xy: 4..8,
                    closed: true,
                },
            ],
        };
        let square = |lo, hi| GridRect {
            min_x: lo,
            min_y: lo,
            max_x: hi,
            max_y: hi,
        };
        assert!(filled(&input, square(5, 15)), "inside the polygon");
        assert!(!filled(&input, square(40, 50)), "inside its hole");
    }
}
