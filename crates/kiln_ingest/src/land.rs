use std::ops::Range;

use kiln_core::report::Run;
use kiln_core::{Counter, Counts, GRID_SHIFT, GridRect, GridXY, Pos};
use kiln_geom::{
    Chain, Chains, ClipScratch, Rings, Status, UnionScratch, clip_close, intersect, walk,
};
use rayon::prelude::*;

use crate::country::{self, Divisions, cell, grid_level};
use crate::map::{Polygon, Ring, Scratch};
use crate::{IngestCtx, IngestError, Result, map};

// Overture's land: country and dependency areas with `is_land`, indexed by a cell grid over their bounds.
pub(crate) struct Land {
    xy: Vec<Pos>,
    ends: Vec<u32>,
    level: u8,
    origin: [u32; 2],
    size: [u32; 2],
    winding: Vec<i8>,
    mixed: Vec<u32>,
    starts: Vec<u32>,
    edges: Vec<u32>,
}

#[derive(Default)]
pub(crate) struct LandScratch {
    edges: Vec<u32>,
    feature: Rings,
    chains: Chains,
    land: Rings,
    out: Rings,
    kept: Kept,
    clip: ClipScratch,
    union: UnionScratch,
}

#[derive(Default)]
struct Kept {
    xy: Vec<Pos>,
    rings: Vec<u32>,
    polygons: Vec<u32>,
}

// Whether a cleaned polygon feature of a dataset with `on_land` stays: false when wholly off land; a failed cut stays uncut and is counted.
pub(crate) fn keep(
    land: Option<&Land>,
    on_land: bool,
    s: &mut Scratch,
    counts: &mut Counts,
) -> bool {
    let Some(land) = land.filter(|_| on_land) else {
        return true;
    };
    match land.cut(s) {
        Status::Empty => false,
        Status::Failed => {
            counts[Counter::LandCutFailed] += 1;
            true
        }
        Status::Done | Status::Moved => true,
    }
}

impl Land {
    pub fn load(ctx: &IngestCtx, run: &Run) -> Result<Land> {
        let Divisions {
            areas, unflagged, ..
        } = country::divisions(ctx, "is_land", false, true)?;
        if let Some(file) = unflagged {
            return Err(IngestError::Data(format!("{file}: no `is_land` column")));
        }
        let count = areas.len();
        let mut xy = Vec::with_capacity(areas.iter().map(|(_, s)| s.xy.len()).sum());
        let mut ends = Vec::with_capacity(areas.iter().map(|(_, s)| s.ends.len()).sum());
        for (_, shape) in areas {
            let base = xy.len() as u32;
            xy.extend_from_slice(&shape.xy);
            ends.extend(shape.ends.iter().map(|e| base + e));
        }
        let land = Land::build(xy, ends);
        run.add_note(format!(
            "land: {count} areas, {} rings, {} points; grid level {}, {}x{} cells, {} mixed; {} bytes",
            land.ends.len(),
            land.xy.len(),
            land.level,
            land.size[0],
            land.size[1],
            land.mixed.len(),
            land.bytes()
        ));
        Ok(land)
    }

    pub fn bytes(&self) -> u64 {
        (size_of_val(self.xy.as_slice())
            + size_of_val(self.ends.as_slice())
            + size_of_val(self.winding.as_slice())
            + size_of_val(self.mixed.as_slice())
            + size_of_val(self.starts.as_slice())
            + size_of_val(self.edges.as_slice())) as u64
    }

    fn build(xy: Vec<Pos>, ends: Vec<u32>) -> Land {
        let mut land = Land {
            xy,
            ends,
            level: 0,
            origin: [0; 2],
            size: [0; 2],
            winding: Vec::new(),
            mixed: Vec::new(),
            starts: vec![0],
            edges: Vec::new(),
        };
        let Some((level, origin, size)) = bounds(&land.xy) else {
            return land;
        };
        (land.level, land.origin, land.size) = (level, origin, size);
        let rings: Vec<Range<u32>> = (0..land.ends.len()).map(|r| land.ring(r)).collect();
        (land.mixed, land.starts, land.edges) = land.cell_edges(&rings);
        land.winding = land.corners(&rings);
        land
    }

    fn cell_edges(&self, rings: &[Range<u32>]) -> (Vec<u32>, Vec<u32>, Vec<u32>) {
        let (xy, level, origin, size) = (&self.xy, self.level, self.origin, self.size);
        let at = |[x, y]: [u32; 2]| {
            let (x, y) = (x.wrapping_sub(origin[0]), y.wrapping_sub(origin[1]));
            (x < size[0] && y < size[1]).then(|| y * size[0] + x)
        };
        let mut pairs: Vec<(u32, u32)> = rings
            .par_iter()
            .map_init(Vec::new, |cells, r| {
                let mut out = Vec::new();
                for i in r.clone() {
                    walk(xy[i as usize], xy[next(r, i) as usize], level, cells);
                    out.extend(cells.iter().filter_map(|&c| Some((at(c)?, i))));
                }
                out
            })
            .flatten_iter()
            .collect();
        pairs.par_sort_unstable();
        pairs.dedup();
        let (mut mixed, mut starts) = (Vec::new(), Vec::new());
        for (k, &(c, _)) in (0u32..).zip(&pairs) {
            if mixed.last() != Some(&c) {
                mixed.push(c);
                starts.push(k);
            }
        }
        starts.push(pairs.len() as u32);
        mixed.shrink_to_fit();
        starts.shrink_to_fit();
        let mut edges = Vec::with_capacity(pairs.len());
        edges.extend(pairs.iter().map(|p| p.1));
        (mixed, starts, edges)
    }

    fn corners(&self, rings: &[Range<u32>]) -> Vec<i8> {
        let (xy, origin, size) = (&self.xy, self.origin, self.size);
        let shift = self.shift();
        let step = 1i64 << shift;
        let (top, bottom) = (i64::from(origin[1]), i64::from(origin[1] + size[1]));
        let mut hits: Vec<(u32, i64, i8)> = rings
            .par_iter()
            .flat_map_iter(|r| {
                r.clone().flat_map(move |i| {
                    let (a, b) = (xy[i as usize], xy[next(r, i) as usize]);
                    let (ax, ay) = (i64::from(a[0]), i64::from(a[1]));
                    let (dx, dy) = (i64::from(b[0]) - ax, i64::from(b[1]) - ay);
                    let (lo, hi) = (ay.min(ay + dy), ay.max(ay + dy));
                    let sign = if dy < 0 { 1 } else { -1 };
                    let from = ((lo + step - 1) >> shift).max(top);
                    let to = ((hi + step - 1) >> shift).min(bottom);
                    (from..to).map(move |row| {
                        let (num, den) = (((row << shift) - ay) * dx, dy);
                        let (num, den) = if den < 0 { (-num, -den) } else { (num, den) };
                        let x = ax - (-num).div_euclid(den);
                        ((row - top) as u32, x, sign)
                    })
                })
            })
            .collect();
        hits.par_sort_unstable_by_key(|h| (h.0, h.1));
        let mut winding = vec![0i8; size[0] as usize * size[1] as usize];
        winding
            .par_chunks_mut(size[0] as usize)
            .zip(0u32..size[1])
            .for_each(|(out, y)| {
                let from = hits.partition_point(|h| h.0 < y);
                let row = &hits[from..from + hits[from..].partition_point(|h| h.0 == y)];
                let (mut sum, mut k) = (0i32, 0);
                for (x, w) in (origin[0]..).zip(out.iter_mut()) {
                    let corner = i64::from(x) << shift;
                    while let Some(h) = row.get(k).filter(|h| h.1 <= corner) {
                        sum += i32::from(h.2);
                        k += 1;
                    }
                    *w = sum.clamp(i8::MIN.into(), i8::MAX.into()) as i8;
                }
            });
        winding
    }

    fn shift(&self) -> u32 {
        32 - GRID_SHIFT - u32::from(self.level)
    }

    fn ring(&self, r: usize) -> Range<u32> {
        let start = if r == 0 { 0 } else { self.ends[r - 1] };
        start..self.ends[r]
    }

    // One cleaned polygon feature cut to land in place, polygon by polygon: `Empty` when wholly off land, `Failed` when left uncut.
    pub fn cut(&self, s: &mut Scratch) -> Status {
        let Scratch {
            wkb,
            rings,
            polygons,
            land: ls,
            ..
        } = s;
        let kept = &mut ls.kept;
        kept.xy.clear();
        kept.rings.clear();
        kept.polygons.clear();
        let (mut changed, mut moved) = (false, false);
        for polygon in polygons.iter() {
            match self.cut_polygon(&wkb.xy, &rings[polygon.rings.clone()], polygon, ls) {
                None => {}
                Some(Status::Failed) => return Status::Failed,
                Some(status) => {
                    changed = true;
                    moved |= status == Status::Moved;
                }
            }
        }
        if !changed {
            return Status::Done;
        }
        let kept = &mut ls.kept;
        std::mem::swap(&mut wkb.xy, &mut kept.xy);
        std::mem::swap(&mut wkb.rings, &mut kept.rings);
        std::mem::swap(&mut wkb.polygons, &mut kept.polygons);
        match (map::clean(wkb, rings, polygons), moved) {
            (false, _) => Status::Empty,
            (true, false) => Status::Done,
            (true, true) => Status::Moved,
        }
    }

    fn cut_polygon(
        &self,
        xy: &[Pos],
        rings: &[Ring],
        polygon: &Polygon,
        ls: &mut LandScratch,
    ) -> Option<Status> {
        let (w, o) = (self.size[0], self.origin);
        let (a, b) = (cell(self.level, polygon.lo), cell(self.level, polygon.hi));
        let span = |axis: usize| {
            let from = a[axis].max(o[axis]);
            let to = b[axis].min((o[axis] + self.size[axis]).checked_sub(1)?);
            (from <= to).then(|| (from - o[axis], to - o[axis]))
        };
        let (Some((x0, x1)), Some((y0, y1))) = (span(0), span(1)) else {
            return Some(Status::Empty);
        };
        ls.edges.clear();
        for y in y0..=y1 {
            let from = self.mixed.partition_point(|&c| c < y * w + x0);
            let to = self.mixed.partition_point(|&c| c <= y * w + x1);
            for k in from..to {
                let (first, last) = (self.starts[k], self.starts[k + 1]);
                ls.edges
                    .extend_from_slice(&self.edges[first as usize..last as usize]);
            }
        }
        let corner = i32::from(self.winding[(y0 * w + x0) as usize]);
        if ls.edges.is_empty() {
            if corner <= 0 {
                return Some(Status::Empty);
            }
            let kept = &mut ls.kept;
            for r in rings {
                kept.xy
                    .extend_from_slice(&xy[r.start as usize..r.end as usize]);
                kept.rings.push(kept.xy.len() as u32);
            }
            kept.polygons.push(kept.rings.len() as u32);
            return None;
        }
        ls.edges.sort_unstable();
        ls.edges.dedup();
        self.chains(&ls.edges, &mut ls.chains);

        let shift = self.shift();
        let at = |c: u32| (c << shift) as i32;
        let rect = GridRect {
            min_x: at(o[0] + x0),
            min_y: at(o[1] + y0),
            max_x: at(o[0] + x1 + 1),
            max_y: at(o[1] + y1 + 1),
        };
        ls.land.clear();
        clip_close(&ls.chains, rect, corner, &mut ls.clip, &mut ls.land);

        let feature = &mut ls.feature;
        feature.clear();
        for r in rings {
            let start = feature.xy.len() as u32;
            feature
                .xy
                .extend(xy[r.start as usize..r.end as usize].iter().map(grid));
            feature.rings.push(start..feature.xy.len() as u32);
        }
        feature.polygons.push(0..feature.rings.len() as u32);
        feature.features.push(0..1);
        let status = intersect(feature, &ls.land, true, None, &mut ls.union, &mut ls.out);
        if matches!(status, Status::Done | Status::Moved) {
            let (out, kept) = (&ls.out, &mut ls.kept);
            for polygon in &out.polygons {
                for r in &out.rings[polygon.start as usize..polygon.end as usize] {
                    let ring = &out.xy[r.start as usize..r.end as usize];
                    kept.xy
                        .extend(ring.iter().map(|p| [p.x as u32, p.y as u32]));
                    kept.rings.push(kept.xy.len() as u32);
                }
                kept.polygons.push(kept.rings.len() as u32);
            }
        }
        Some(status)
    }

    fn chains(&self, edges: &[u32], out: &mut Chains) {
        out.clear();
        let mut k = 0;
        while k < edges.len() {
            let r = self.ring(self.ends.partition_point(|&end| end <= edges[k]));
            let n = k + edges[k..].partition_point(|&e| e < r.end);
            let ids = &edges[k..n];
            k = n;
            if ids.len() == r.len() {
                let start = out.xy.len() as u32;
                out.xy
                    .extend(self.xy[r.start as usize..r.end as usize].iter().map(grid));
                out.chains.push(Chain {
                    xy: start..out.xy.len() as u32,
                    closed: true,
                });
                continue;
            }
            let wraps = ids[0] == r.start && ids[ids.len() - 1] == r.end - 1;
            let mut runs = ids.chunk_by(|a, b| b - a == 1);
            let head = if wraps { runs.next() } else { None };
            let mut runs = runs.peekable();
            while let Some(run) = runs.next() {
                let tail = if runs.peek().is_none() { head } else { None };
                let start = out.xy.len() as u32;
                let run = run.iter().chain(tail.into_iter().flatten());
                let mut last = r.start;
                for &e in run {
                    out.xy.push(grid(&self.xy[e as usize]));
                    last = e;
                }
                let end = if last + 1 == r.end { r.start } else { last + 1 };
                out.xy.push(grid(&self.xy[end as usize]));
                out.chains.push(Chain {
                    xy: start..out.xy.len() as u32,
                    closed: false,
                });
            }
        }
    }
}

fn grid(p: &Pos) -> GridXY {
    GridXY {
        x: p[0] as i32,
        y: p[1] as i32,
    }
}

fn bounds(xy: &[Pos]) -> Option<(u8, [u32; 2], [u32; 2])> {
    let &first = xy.first()?;
    let (lo, hi) = xy.iter().fold((first, first), |(lo, hi), p| {
        (
            [lo[0].min(p[0]), lo[1].min(p[1])],
            [hi[0].max(p[0]), hi[1].max(p[1])],
        )
    });
    let level = grid_level(lo, hi);
    let (origin, last) = (cell(level, lo), cell(level, hi));
    Some((
        level,
        origin,
        [last[0] - origin[0] + 1, last[1] - origin[1] + 1],
    ))
}

fn next(r: &Range<u32>, i: u32) -> u32 {
    if i + 1 == r.end { r.start } else { i + 1 }
}
