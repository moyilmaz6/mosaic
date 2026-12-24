use std::ops::Range;

use kiln_core::{Counter, Counts, GridXY, KeepZoom};
use kiln_geom::{Rings, Status, feature_valid, reduce_ring, snap, union};

use super::{At, Found, OutFeat, TILE_GRID, UnitScratch};
use crate::BakeError;
use crate::chain::PieceRef;
use crate::clock::Phase;
use crate::rule::Rule;

pub(super) enum Common {
    Ring,
    Collapsed,
    Undecided,
}

pub(super) fn common(p: &PieceRef<'_>, vertex_t: KeepZoom, at: &At<'_>, out: &mut Rings) -> Common {
    let t = vertex_t;
    let n = p.xy.len();
    let mut kept = Shoelace::default();
    let (mut min, mut min_at) = (GridXY::default(), 0);
    for k in 0..n {
        if !p.keep[k].present(t) {
            continue;
        }
        let q = p.at(k);
        if kept.first.is_none() || q < min {
            (min, min_at) = (q, k);
        }
        kept.add(q);
    }
    let area = kept.area();
    if area == 0 {
        return Common::Collapsed;
    }
    if area < 0 {
        return Common::Undecided;
    }
    let start = out.xy.len();
    let mut last = None;
    for k in (min_at..n).chain(0..min_at) {
        if !p.keep[k].present(t) {
            continue;
        }
        let q = p.at(k);
        if last == Some(q) {
            continue;
        }
        last = Some(q);
        out.xy.push(at.grid.shape_point(q));
    }
    if last == Some(min) && out.xy.len() > start + 1 {
        out.xy.pop();
    }
    if !reduce_ring(&mut out.xy, start) {
        return Common::Collapsed;
    }
    let ring = out.rings.len() as u32;
    out.rings.push(start as u32..out.xy.len() as u32);
    let polygon = out.polygons.len() as u32;
    out.polygons.push(ring..ring + 1);
    out.features.push(polygon..polygon + 1);
    Common::Ring
}

// Twice a ring's signed area, exact while coordinates stay under 2^29.
#[derive(Default)]
struct Shoelace {
    first: Option<GridXY>,
    prev: GridXY,
    sum: i64,
}

impl Shoelace {
    #[inline]
    fn add(&mut self, q: GridXY) {
        if self.first.is_none() {
            self.first = Some(q);
        } else {
            let p = self.prev;
            let t = i64::from(p.x) * i64::from(q.y) - i64::from(q.x) * i64::from(p.y);
            self.sum = self.sum.wrapping_add(t);
        }
        self.prev = q;
    }

    fn area(&self) -> i64 {
        let Some(f) = self.first else {
            return 0;
        };
        let p = self.prev;
        self.sum
            .wrapping_add(i64::from(p.x) * i64::from(f.y) - i64::from(f.x) * i64::from(p.y))
    }
}

pub(super) struct Clipped {
    pub(super) found: Found,
    pub(super) f: usize,
    pub(super) snapped: bool,
    pub(super) signed: bool,
}

pub(super) fn finish(
    rule: &Rule<'_>,
    clipped: Clipped,
    at: &At<'_>,
    s: &mut UnitScratch,
    counts: &mut Counts,
) -> Result<(), BakeError> {
    let Clipped {
        found,
        f,
        snapped,
        signed,
    } = clipped;
    let out = &mut s.out;
    if !snapped {
        snap(out, f, &at.grid);
    }
    if out.features[f].is_empty() {
        out.features.pop();
        counts[Counter::DroppedEmptyAfterClip] += 1;
        return Ok(());
    }
    if signed || (!rule.merge && !feature_valid(out, f, &mut s.valid)) {
        counts[Counter::FeaturesRepaired] += 1;
        s.clock.to(Phase::Union);
        let done = repair(rule.check_union, f, s, counts);
        s.clock.to(Phase::Polygons);
        if !done {
            return Err(at.union_failed());
        }
        if s.out.features.len() == f {
            return Ok(());
        }
    }
    let Found {
        src,
        shard,
        row,
        prog,
        saved,
    } = found;
    let view = &rule.sources[usize::from(src)].shards[usize::from(shard)].view;
    let feature = view.feature(row);
    s.feats.push(OutFeat {
        tiebreak: feature.tiebreak,
        id: feature.id().0,
        part: 0,
        prog,
        saved,
        src,
        shard,
        row,
    });
    Ok(())
}

fn repair(check: bool, f: usize, s: &mut UnitScratch, counts: &mut Counts) -> bool {
    let UnitScratch {
        out,
        groups,
        unioned,
        union: us,
        status,
        ..
    } = s;
    groups.clear();
    let polygons = copy_feature(out, f, &mut groups.rings);
    groups.rings.features.push(polygons);
    groups.groups.push(0..1);
    union(groups, check, Some(TILE_GRID), us, unioned, status);
    counts[Counter::UnionCalls] += 1;
    counts[Counter::UnionVertices] += groups.rings.xy.len() as u64;
    if status[0] == Status::Failed {
        return false;
    }
    status[0].count(counts);
    let p0 = out.features[f].start as usize;
    let r0 = out.polygons[p0].start as usize;
    let x0 = out.rings[r0].start as usize;
    out.features.truncate(f);
    out.polygons.truncate(p0);
    out.rings.truncate(r0);
    out.xy.truncate(x0);
    if !unioned.features[0].is_empty() {
        let polygons = copy_feature(unioned, 0, out);
        out.features.push(polygons);
    }
    true
}

pub(super) fn copy_feature(src: &Rings, f: usize, dst: &mut Rings) -> Range<u32> {
    let p0 = dst.polygons.len() as u32;
    for p in src.features[f].clone() {
        let r0 = dst.rings.len() as u32;
        for r in src.polygons[p as usize].clone() {
            let xy = &src.rings[r as usize];
            let x0 = dst.xy.len() as u32;
            dst.xy
                .extend_from_slice(&src.xy[xy.start as usize..xy.end as usize]);
            dst.rings.push(x0..dst.xy.len() as u32);
        }
        dst.polygons.push(r0..dst.rings.len() as u32);
    }
    p0..dst.polygons.len() as u32
}
