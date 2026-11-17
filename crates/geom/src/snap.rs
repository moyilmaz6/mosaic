use std::ops::Range;

use kiln_core::{Frame, GRID_SHIFT, GridXY, Node};

use crate::valid::area2;
use crate::{Lines, Rings};

// Frame grid steps -> the tile extent grid of `tile`, world-aligned; drops what collapses.
pub fn snap(rings: &mut Rings, tile: Node, frame: Frame, extent: u32) {
    TileGrid::new(tile, frame, extent).apply(&mut rings.xy);
    let Rings {
        xy,
        rings,
        polygons,
        features,
    } = rings;
    let (mut n_xy, mut n_rings, mut n_polygons) = (0, 0, 0);
    for f in features.iter_mut() {
        let first_polygon = n_polygons;
        for p in f.clone() {
            let first_ring = n_rings;
            for r in polygons[p as usize].clone() {
                let n = reduce(xy, to_usize(rings[r as usize].clone()), n_xy);
                if n >= 3 && area2(&xy[n_xy..n_xy + n]) != 0 {
                    rings[n_rings] = n_xy as u32..(n_xy + n) as u32;
                    n_rings += 1;
                    n_xy += n;
                } else if n_rings == first_ring {
                    break;
                }
            }
            if n_rings > first_ring {
                polygons[n_polygons] = first_ring as u32..n_rings as u32;
                n_polygons += 1;
            }
        }
        *f = first_polygon as u32..n_polygons as u32;
    }
    xy.truncate(n_xy);
    rings.truncate(n_rings);
    polygons.truncate(n_polygons);
}

// Lines to the tile extent grid; drops repeated points and the lines that collapse to one point.
pub fn snap_lines(lines: &mut Lines, tile: Node, frame: Frame, extent: u32) {
    TileGrid::new(tile, frame, extent).apply(&mut lines.xy);
    let Lines {
        xy,
        lines,
        features,
    } = lines;
    let (mut n_xy, mut n_lines) = (0, 0);
    for f in features.iter_mut() {
        let first_line = n_lines;
        for l in f.clone() {
            let start = n_xy;
            for i in to_usize(lines[l as usize].clone()) {
                if n_xy == start || xy[n_xy - 1] != xy[i] {
                    xy[n_xy] = xy[i];
                    n_xy += 1;
                }
            }
            if n_xy - start >= 2 {
                lines[n_lines] = start as u32..n_xy as u32;
                n_lines += 1;
            } else {
                n_xy = start;
            }
        }
        *f = first_line as u32..n_lines as u32;
    }
    xy.truncate(n_xy);
    lines.truncate(n_lines);
}

// The same coordinate mapping for points and for lines as they are; removes nothing.
pub fn snap_xy(xy: &mut [GridXY], tile: Node, frame: Frame, extent: u32) {
    TileGrid::new(tile, frame, extent).apply(xy);
}

struct TileGrid {
    x: i64,
    y: i64,
    extent: i128,
    size: i128,
}

impl TileGrid {
    fn new(tile: Node, frame: Frame, extent: u32) -> TileGrid {
        let shift = 32 - u32::from(tile.z);
        TileGrid {
            x: frame.x - (i64::from(tile.x) << shift),
            y: frame.y - (i64::from(tile.y) << shift),
            extent: i128::from(extent),
            size: 1 << shift,
        }
    }

    fn apply(&self, xy: &mut [GridXY]) {
        for p in xy {
            *p = GridXY {
                x: self.axis(self.x, p.x),
                y: self.axis(self.y, p.y),
            };
        }
    }

    // Nearest tile unit, ties up: shifting by whole tiles shifts the result by whole extents.
    fn axis(&self, origin: i64, g: i32) -> i32 {
        let world = i128::from(origin + (i64::from(g) << GRID_SHIFT));
        (2 * world * self.extent + self.size).div_euclid(2 * self.size) as i32
    }
}

fn to_usize(r: Range<u32>) -> Range<usize> {
    r.start as usize..r.end as usize
}

// Writes the ring at `src` to `at..` without repeated points or spikes, starting at its smallest vertex.
fn reduce(xy: &mut [GridXY], src: Range<usize>, at: usize) -> usize {
    let mut len = 0;
    for r in src {
        let p = xy[r];
        if len > 0 && xy[at + len - 1] == p {
            continue;
        }
        if len > 1 && xy[at + len - 2] == p {
            len -= 1;
            continue;
        }
        xy[at + len] = p;
        len += 1;
    }
    let mut lo = 0;
    while len - lo >= 3 {
        let (first, last) = (xy[at + lo], xy[at + len - 1]);
        if last == first || xy[at + len - 2] == first {
            len -= 1;
        } else if last == xy[at + lo + 1] {
            lo += 1;
        } else {
            break;
        }
    }
    let n = len - lo;
    xy.copy_within(at + lo..at + len, at);
    let ring = &mut xy[at..at + n];
    if let Some(min) = (0..n).min_by_key(|&i| ring[i]) {
        ring.rotate_left(min);
    }
    n
}
