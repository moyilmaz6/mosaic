use std::fs;
use std::path::Path;

use kiln_core::{Node, elevation_file};
use tessera::{ReliefLayer, relief_side};

use crate::BakeError;

// Decoded source tiles a bake thread holds at once.
pub(crate) const RELIEF_SOURCES: usize = 32;
const SOURCE_SIDE: i64 = 256;
const SOURCE_PIXELS: usize = 256 * 256;
// A terrarium pixel's value in 1/256 m is R·65536 + G·256 + B less this.
const TERRARIUM_ZERO: i32 = 8_388_608;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ReliefRule {
    // Index into the manifest's layer list: after every other layer.
    pub layer: u16,
    pub min_zoom: u8,
    pub max_zoom: u8,
    pub cells: u16,
}

impl ReliefRule {
    pub fn at(self, z: u8) -> bool {
        self.min_zoom <= z && z <= self.max_zoom
    }
}

// What a relief tile's posts read: source zoom `zs`, `w` source pixels across the world, posts
// `m` pixels apart, each the mean of a `b` by `b` box; the boxes span `span` pixels from (x0, y0).
struct Reach {
    zs: u8,
    w: i64,
    m: i64,
    b: i64,
    x0: i64,
    y0: i64,
    span: i64,
}

fn reach(tile: Node, cells: u16) -> Reach {
    let (z, n) = (i64::from(tile.z), i64::from(cells));
    let zs = (z + i64::from(cells.trailing_zeros()) - 8).max(0);
    let w = SOURCE_SIDE << zs;
    let m = w / (n << z);
    let b = m.max(2);
    Reach {
        zs: zs as u8,
        w,
        m,
        b,
        x0: (i64::from(tile.x) * n - 1) * m - b / 2,
        y0: (i64::from(tile.y) * n - 1) * m - b / 2,
        span: (n + 2) * m + b,
    }
}

// The source tiles the posts of relief tile `tile` read, sorted and without repeats.
pub(crate) fn sources(tile: Node, cells: u16) -> Vec<Node> {
    let r = reach(tile, cells);
    let across = 1i64 << r.zs;
    let row = |y: i64| y.clamp(0, r.w - 1) / SOURCE_SIDE;
    let mut columns: Vec<u32> = (r.x0.div_euclid(SOURCE_SIDE)
        ..=(r.x0 + r.span - 1).div_euclid(SOURCE_SIDE))
        .map(|c| c.rem_euclid(across) as u32)
        .collect();
    columns.sort_unstable();
    columns.dedup();
    (row(r.y0)..=row(r.y0 + r.span - 1))
        .flat_map(|y| {
            columns.iter().map(move |&x| Node {
                z: r.zs,
                x,
                y: y as u32,
            })
        })
        .collect()
}

// The decoded source tiles, least recently used first out, and the window of source pixels one
// relief tile reads.
#[derive(Default)]
pub(crate) struct ReliefScratch {
    held: Vec<Held>,
    clock: u64,
    window: Vec<i32>,
    pub alone: tessera::Tile,
    pub bytes: Vec<u8>,
}

struct Held {
    tile: Node,
    used: u64,
    // Heights in 1/256 m, row by row.
    pixels: Vec<i32>,
}

impl ReliefScratch {
    fn source(&mut self, dir: &Path, tile: Node, decodes: &mut u64) -> Result<usize, BakeError> {
        self.clock += 1;
        if let Some(i) = self.held.iter().position(|h| h.tile == tile) {
            self.held[i].used = self.clock;
            return Ok(i);
        }
        let path = elevation_file(dir, tile);
        let refused = |message: String| BakeError::Elevation {
            path: path.clone(),
            message,
        };
        let bytes = fs::read(&path).map_err(|e| refused(e.to_string()))?;
        let (width, height, rgba) = kiln_png::decode(&bytes).map_err(refused)?;
        if (width, height) != (256, 256) {
            return Err(refused(format!(
                "{width} by {height} pixels, not 256 by 256"
            )));
        }
        *decodes += 1;
        let slot = if self.held.len() < RELIEF_SOURCES {
            self.held.push(Held {
                tile,
                used: 0,
                pixels: Vec::with_capacity(SOURCE_PIXELS),
            });
            self.held.len() - 1
        } else {
            (0..self.held.len())
                .min_by_key(|&i| self.held[i].used)
                .expect("the cache is full")
        };
        let held = &mut self.held[slot];
        held.tile = tile;
        held.used = self.clock;
        held.pixels.clear();
        held.pixels
            .extend(rgba.as_chunks::<4>().0.iter().map(|&[r, g, b, _]| {
                (i32::from(r) << 16 | i32::from(g) << 8 | i32::from(b)) - TERRARIUM_ZERO
            }));
        Ok(slot)
    }
}

// The heights of relief tile `tile`, read from the elevation files under `dir`.
pub(crate) fn unit(
    dir: &Path,
    rule: ReliefRule,
    tile: Node,
    s: &mut ReliefScratch,
    decodes: &mut u64,
) -> Result<ReliefLayer, BakeError> {
    let r = reach(tile, rule.cells);
    let span = r.span as usize;
    s.window.clear();
    s.window.resize(span * span, 0);
    for row in 0..span {
        let y = (r.y0 + row as i64).clamp(0, r.w - 1);
        let (ty, iy) = (y / SOURCE_SIDE, (y % SOURCE_SIDE) as usize);
        let mut c = 0;
        while c < span {
            let x = (r.x0 + c as i64).rem_euclid(r.w);
            let (tx, ix) = (x / SOURCE_SIDE, (x % SOURCE_SIDE) as usize);
            let run = (SOURCE_SIDE as usize - ix).min(span - c);
            let source = Node {
                z: r.zs,
                x: tx as u32,
                y: ty as u32,
            };
            let i = s.source(dir, source, decodes)?;
            let from = iy * SOURCE_SIDE as usize + ix;
            s.window[row * span + c..][..run].copy_from_slice(&s.held[i].pixels[from..][..run]);
            c += run;
        }
    }
    let side = relief_side(rule.cells);
    let (m, b) = (r.m as usize, r.b as usize);
    let whole = 256 * r.b * r.b;
    let mut heights = Vec::with_capacity(side * side);
    let mut sums = vec![0i64; side];
    for j in 0..side {
        sums.fill(0);
        for row in s.window[j * m * span..].chunks_exact(span).take(b) {
            for (i, sum) in sums.iter_mut().enumerate() {
                *sum += row[i * m..][..b].iter().map(|&v| i64::from(v)).sum::<i64>();
            }
        }
        heights.extend(sums.iter().map(|&sum| metres(sum, whole)));
    }
    Ok(ReliefLayer {
        layer: rule.layer,
        heights,
    })
}

// `sum` over `whole`, rounded half away from zero and clamped to i16.
fn metres(sum: i64, whole: i64) -> i16 {
    let q = (2 * sum.abs() + whole) / (2 * whole) * sum.signum();
    q.clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i16
}
