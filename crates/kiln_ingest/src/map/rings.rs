use std::f64::consts::{PI, TAU};
use std::ops::{Add, Mul, Sub};

use kiln_core::{GRID_SHIFT, Pos, tiebreak, unproject};
use kiln_geom::{LabelScratch, label_anchor};
use kiln_math as math;

use crate::wkb::Wkb;

const EARTH_RADIUS_M: f64 = 6_371_008.8;
// Metres per world unit at the equator.
const M_PER_UNIT: f64 = TAU * EARTH_RADIUS_M / 4_294_967_296.0;
// ln(1 + 1e-4): the largest log scale error of the flat area that keeps it within 1e-4.
const AREA_LOG_ERROR: f64 = 9.999_500_033_330_834e-5;

#[derive(Default)]
pub(super) struct Labeler {
    pub(super) areas: Vec<f64>,
    pub(super) xy: Vec<Pos>,
    pub(super) ends: Vec<u32>,
    pub(super) scratch: LabelScratch,
}

impl Labeler {
    pub(super) fn anchor(&mut self, xy: &[Pos], rings: &[Ring], polygons: &[Polygon]) -> Pos {
        let largest = self
            .largest(xy, rings, polygons, None)
            .expect("a mapped polygon feature has a polygon");
        self.gather(xy, rings, &polygons[largest]);
        label_anchor(&self.xy, &self.ends, &mut self.scratch)
    }

    pub(super) fn largest(
        &self,
        xy: &[Pos],
        rings: &[Ring],
        polygons: &[Polygon],
        extent: Option<[Pos; 2]>,
    ) -> Option<usize> {
        let first = |p: &Polygon| tiebreak(xy[rings[p.rings.start].start as usize]);
        let meets = |p: &Polygon| {
            extent.is_none_or(|[lo, hi]| (0..2).all(|i| p.lo[i] <= hi[i] && lo[i] <= p.hi[i]))
        };
        let (largest, _) = self
            .areas
            .iter()
            .zip(polygons)
            .enumerate()
            .filter(|(_, (_, p))| meets(p))
            .min_by(|(_, (a, p)), (_, (b, q))| {
                b.total_cmp(a).then_with(|| first(p).cmp(&first(q)))
            })?;
        Some(largest)
    }

    pub(super) fn gather(&mut self, xy: &[Pos], rings: &[Ring], polygon: &Polygon) {
        self.xy.clear();
        self.ends.clear();
        for r in &rings[polygon.rings.clone()] {
            self.xy
                .extend_from_slice(&xy[r.start as usize..r.end as usize]);
            self.ends.push(self.xy.len() as u32);
        }
    }
}

pub(crate) struct Ring {
    pub start: u32,
    pub end: u32,
    pub outer: bool,
    // Planar area in world units^2.
    pub size: f64,
}

pub(crate) struct Polygon {
    pub rings: std::ops::Range<usize>,
    pub lo: Pos,
    pub hi: Pos,
}

// Rings cleaned in place and grouped by polygon (a polygon without its outer ring is dropped); false when none is left.
pub(crate) fn clean(wkb: &mut Wkb, rings: &mut Vec<Ring>, polygons: &mut Vec<Polygon>) -> bool {
    rings.clear();
    polygons.clear();
    let mut ring = 0;
    for &polygon_end in &wkb.polygons {
        let first = rings.len();
        let (mut lo, mut hi) = ([u32::MAX; 2], [0; 2]);
        for r in ring..polygon_end as usize {
            let start = if r == 0 { 0 } else { wkb.rings[r - 1] };
            let outer = r == ring;
            let xy = &mut wkb.xy[start as usize..wkb.rings[r] as usize];
            let Some((n, size, rlo, rhi)) = clean_ring(xy, outer) else {
                if outer {
                    break;
                }
                continue;
            };
            lo = [lo[0].min(rlo[0]), lo[1].min(rlo[1])];
            hi = [hi[0].max(rhi[0]), hi[1].max(rhi[1])];
            rings.push(Ring {
                start,
                end: start + n as u32,
                outer,
                size,
            });
        }
        ring = polygon_end as usize;
        if rings.len() > first {
            polygons.push(Polygon {
                rings: first..rings.len(),
                lo,
                hi,
            });
        }
    }
    !rings.is_empty()
}

// Unclosed, outer rings clockwise in y-down: length, planar size and extent; None under 3 distinct vertices.
fn clean_ring(xy: &mut [Pos], outer: bool) -> Option<(usize, f64, Pos, Pos)> {
    let mut n = xy.len();
    while n > 1 && xy[n - 1] == xy[0] {
        n -= 1;
    }
    let ring = &mut xy[..n];
    let first = *ring.first()?;
    let second = *ring.iter().find(|&&v| v != first)?;
    ring.iter().find(|&&v| v != first && v != second)?;
    let (lo, hi) = ring.iter().fold(([u32::MAX; 2], [0; 2]), |(lo, hi), p| {
        (
            [lo[0].min(p[0]), lo[1].min(p[1])],
            [hi[0].max(p[0]), hi[1].max(p[1])],
        )
    });
    let area2 = if hi[0] - lo[0] < 1 << 16 && hi[1] - lo[1] < 1 << 16 && n < 1 << 30 {
        i128::from(shoelace::<i64>(ring))
    } else {
        shoelace::<i128>(ring)
    };
    if area2 != 0 && (area2 > 0) != outer {
        ring[1..].reverse();
    }
    let size = area2.unsigned_abs() as f64 * f64::from(1u32 << (2 * GRID_SHIFT - 1));
    Some((n, size, lo, hi))
}

// Twice the signed shoelace area in grid steps^2, exact while T holds every term.
fn shoelace<T>(ring: &[Pos]) -> T
where
    T: Copy + Default + From<u32> + Add<Output = T> + Sub<Output = T> + Mul<Output = T>,
{
    let o = ring[0];
    let rel = |p: &Pos| (T::from(p[0]) - T::from(o[0]), T::from(p[1]) - T::from(o[1]));
    ring.iter()
        .zip(ring.iter().cycle().skip(1))
        .fold(T::default(), |sum, (a, b)| {
            let ((x0, y0), (x1, y1)) = (rel(a), rel(b));
            sum + (x0 * y1 - x1 * y0)
        })
}

// Flat area times cos^2(lat) at the mid Mercator y; the log error is bounded by dpsi * min(1, |psi|max).
pub(crate) fn polygon_area(xy: &[Pos], rings: &[Ring], polygon: &Polygon) -> f64 {
    let psi = |y: u32| PI * (1.0 - f64::from(y) / f64::from(1u32 << (31 - GRID_SHIFT)));
    let (north, south) = (psi(polygon.lo[1]), psi(polygon.hi[1]));
    let sign = |r: &Ring| if r.outer { 1.0 } else { -1.0 };
    if (north - south) * north.abs().max(south.abs()).min(1.0) <= AREA_LOG_ERROR {
        let flat: f64 = rings.iter().map(|r| sign(r) * r.size).sum();
        let c = math::cosh((north + south) / 2.0);
        return flat * (M_PER_UNIT * M_PER_UNIT) / (c * c);
    }
    rings
        .iter()
        .map(|r| sign(r) * ring_area_m2(&xy[r.start as usize..r.end as usize]))
        .sum()
}

fn ring_area_m2(xy: &[Pos]) -> f64 {
    let ll = |p: Pos| {
        let (lon, lat) = unproject(p.into());
        (lon.to_radians(), math::tan(lat.to_radians() / 2.0))
    };
    let first = ll(xy[0]);
    let mut prev = first;
    let mut excess = 0.0;
    for i in 0..xy.len() {
        let next = xy.get(i + 1).map_or(first, |&p| ll(p));
        let ((l1, t1), (l2, t2)) = (prev, next);
        let mut d = l2 - l1;
        if d > PI {
            d -= TAU;
        } else if d < -PI {
            d += TAU;
        }
        excess += 2.0 * math::atan2(math::tan(d / 2.0) * (t1 + t2), 1.0 + t1 * t2);
        prev = next;
    }
    excess.abs() * EARTH_RADIUS_M * EARTH_RADIUS_M
}
