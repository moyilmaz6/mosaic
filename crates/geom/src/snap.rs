use std::ops::Range;

use kiln_core::{Frame, GRID_SHIFT, GridXY, Node};

use crate::valid::area2;
use crate::{Lines, Rings};

// Frame grid steps -> the tile extent grid by `TileGrid::shape_point`; features from `first` on, dropping what collapses.
pub fn snap(rings: &mut Rings, first: usize, grid: &TileGrid) {
    let Rings {
        xy,
        rings,
        polygons,
        features,
    } = rings;
    let Some(head) = features.get(first) else {
        return;
    };
    let mut n_polygons = head.start as usize;
    let mut n_rings = polygons
        .get(n_polygons)
        .map_or(rings.len(), |p| p.start as usize);
    let mut n_xy = rings.get(n_rings).map_or(xy.len(), |r| r.start as usize);
    for p in &mut xy[n_xy..] {
        *p = grid.shape_point(*p);
    }
    for f in &mut features[first..] {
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

// Reduces the snapped ring at `start..` in place as `snap` does; false (and truncated) when it collapses.
pub fn reduce_ring(xy: &mut Vec<GridXY>, start: usize) -> bool {
    let end = xy.len();
    let n = reduce(xy, start..end, start);
    xy.truncate(start + n);
    if n >= 3 && area2(&xy[start..]) != 0 {
        return true;
    }
    xy.truncate(start);
    false
}

// Lines to the tile extent grid; drops repeated points and the lines that collapse to one point.
pub fn snap_lines(lines: &mut Lines, grid: &TileGrid) {
    grid.apply(&mut lines.xy);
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
pub fn snap_xy(xy: &mut [GridXY], grid: &TileGrid) {
    grid.apply(xy);
}

// The map from a unit frame's grid steps to a tile's extent units.
#[derive(Clone, Copy, Debug)]
pub struct TileGrid {
    x: i64,
    y: i64,
    extent: i64,
    shift: u32,
}

impl TileGrid {
    pub fn new(tile: Node, frame: Frame, extent: u32) -> TileGrid {
        let shift = 32 - u32::from(tile.z);
        TileGrid {
            x: frame.x - (i64::from(tile.x) << shift),
            y: frame.y - (i64::from(tile.y) << shift),
            extent: i64::from(extent),
            shift,
        }
    }

    fn apply(&self, xy: &mut [GridXY]) {
        for p in xy {
            *p = self.point(*p);
        }
    }

    #[inline]
    pub fn point(&self, p: GridXY) -> GridXY {
        GridXY {
            x: self.axis(self.x, p.x),
            y: self.axis(self.y, p.y),
        }
    }

    // As `point`, but a coordinate strictly inside the tile stays off its edges, so neighbours meet only where both were cut.
    #[inline]
    pub fn shape_point(&self, p: GridXY) -> GridXY {
        GridXY {
            x: self.inside_axis(self.x, p.x),
            y: self.inside_axis(self.y, p.y),
        }
    }

    #[inline]
    fn inside_axis(&self, origin: i64, g: i32) -> i32 {
        let world = origin + (i64::from(g) << GRID_SHIFT);
        let r = self.axis(origin, g);
        if 0 < world && world < 1 << self.shift {
            r.clamp(1, self.extent as i32 - 1)
        } else {
            r
        }
    }

    // Nearest tile unit, ties up: (2·w·extent + size) / (2·size), a shift since size is a power of two.
    #[inline]
    fn axis(&self, origin: i64, g: i32) -> i32 {
        let world = origin + (i64::from(g) << GRID_SHIFT);
        match (2 * world).checked_mul(self.extent) {
            Some(v) if v.checked_add(1 << self.shift).is_some() => {
                ((v + (1 << self.shift)) >> (self.shift + 1)) as i32
            }
            _ => {
                let size = 1i128 << self.shift;
                (2 * i128::from(world) * i128::from(self.extent) + size).div_euclid(2 * size) as i32
            }
        }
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
