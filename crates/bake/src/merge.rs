#![allow(dead_code)] // skeleton: remove once the unit uses it

use std::cmp::Ordering;

use kiln_core::report::Counters;
use kiln_geom::{RingGroups, Rings, is_valid, union};

use crate::features::{OutFeature, OutValue, UnitFeatures};

// Groups polygon features whose output attributes are all equal (nulls included) and unions each group;
// a group of one valid polygon passes through. The merged feature takes id, tiebreak and class_order
// from its member first in `layer_order` (order::layer_order of the unit's rule).
pub(crate) fn merge(
    input: &UnitFeatures,
    layer_order: impl Fn(&OutFeature, &OutFeature) -> Ordering,
    out: &mut UnitFeatures,
    counters: &mut Counters,
) {
    let fs = &input.features;
    let mut order: Vec<u32> = (0..fs.len() as u32).collect();
    order.sort_unstable_by(|&a, &b| {
        let (a, b) = (&fs[a as usize], &fs[b as usize]);
        cmp_attrs(&a.attrs, &b.attrs).then_with(|| layer_order(a, b))
    });
    let groups =
        order.chunk_by(|&a, &b| cmp_attrs(&fs[a as usize].attrs, &fs[b as usize].attrs).is_eq());
    combine(input, groups, out, counters);
}

// Each feature alone: a valid polygon passes through, an invalid one is a union of one.
pub(crate) fn repair(input: &UnitFeatures, out: &mut UnitFeatures, counters: &mut Counters) {
    let order: Vec<u32> = (0..input.features.len() as u32).collect();
    combine(input, order.chunks(1), out, counters);
}

fn combine<'a>(
    input: &UnitFeatures,
    groups: impl Iterator<Item = &'a [u32]>,
    out: &mut UnitFeatures,
    counters: &mut Counters,
) {
    out.clear(input.kind);
    let geom = |f: u32| input.features[f as usize].geom;
    let mut one = Rings::default();
    let mut pending = RingGroups::default();
    let mut slots = Vec::new();
    for group in groups {
        if let &[f] = group {
            one.clear();
            copy_feature(&input.rings, geom(f), &mut one);
            if is_valid(&one) {
                slots.push((f, None));
                continue;
            }
        }
        let start = pending.rings.features.len() as u32;
        for &f in group {
            copy_feature(&input.rings, geom(f), &mut pending.rings);
        }
        slots.push((group[0], Some(pending.groups.len() as u32)));
        pending
            .groups
            .push(start..pending.rings.features.len() as u32);
    }
    let mut unioned = Rings::default();
    if !pending.groups.is_empty() {
        union(&pending, &mut unioned, counters);
    }
    for (rep, slot) in slots {
        let (src, f) = match slot {
            None => (&input.rings, geom(rep)),
            Some(g) => (&unioned, g),
        };
        if src.features[f as usize].is_empty() {
            continue;
        }
        out.features.push(OutFeature {
            geom: out.rings.features.len() as u32,
            ..input.features[rep as usize].clone()
        });
        copy_feature(src, f, &mut out.rings);
    }
}

fn copy_feature(src: &Rings, f: u32, dst: &mut Rings) {
    let p0 = dst.polygons.len() as u32;
    for p in src.features[f as usize].clone() {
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
    dst.features.push(p0..dst.polygons.len() as u32);
}

fn cmp_attrs(a: &[Option<OutValue>], b: &[Option<OutValue>]) -> Ordering {
    a.iter()
        .zip(b)
        .map(|(x, y)| cmp_value(x.as_ref(), y.as_ref()))
        .find(|o| o.is_ne())
        .unwrap_or(a.len().cmp(&b.len()))
}

fn cmp_value(a: Option<&OutValue>, b: Option<&OutValue>) -> Ordering {
    let rank = |v: Option<&OutValue>| match v {
        None => 0,
        Some(OutValue::Bool(_)) => 1,
        Some(OutValue::I64(_)) => 2,
        Some(OutValue::F64(_)) => 3,
        Some(OutValue::Str(_)) => 4,
    };
    match (a, b) {
        (Some(OutValue::Bool(x)), Some(OutValue::Bool(y))) => x.cmp(y),
        (Some(OutValue::I64(x)), Some(OutValue::I64(y))) => x.cmp(y),
        (Some(OutValue::F64(x)), Some(OutValue::F64(y))) => x.total_cmp(y),
        (Some(OutValue::Str(x)), Some(OutValue::Str(y))) => x.cmp(y),
        _ => rank(a).cmp(&rank(b)),
    }
}
