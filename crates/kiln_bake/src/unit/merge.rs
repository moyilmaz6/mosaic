use std::ops::Range;

use kiln_core::{Counter, Counts, GridXY};
use kiln_geom::{RingGroups, Status, clusters, feature_valid, union};

use super::rings::copy_feature;
use super::{At, TILE_GRID, UnitScratch, bounds, is_square};
use crate::BakeError;
use crate::clock::Phase;
use crate::rule::Rule;

pub(super) struct Pending {
    first: u32,
    unions: Range<u32>,
    kept: Range<u32>,
    single: Range<u32>,
    members: Range<u32>,
    redo: bool,
}

impl Pending {
    fn needs_redo(&self, groups: &RingGroups, status: &[Status]) -> bool {
        let whole = self.unions.len() == 1
            && groups.groups[self.unions.start as usize].len() == self.members.len();
        !whole
            && status[span(&self.unions)]
                .iter()
                .any(|s| matches!(s, Status::Failed | Status::Moved))
    }
}

fn span(r: &Range<u32>) -> Range<usize> {
    r.start as usize..r.end as usize
}

pub(super) fn merge(
    rule: &Rule<'_>,
    corners: &[GridXY; 4],
    at: &At<'_>,
    s: &mut UnitScratch,
    counts: &mut Counts,
) -> Result<(), BakeError> {
    let UnitScratch {
        out,
        cols,
        order,
        rank,
        by_row,
        pending,
        alone,
        boxes,
        sweep,
        touched,
        shown,
        groups,
        unioned,
        status,
        union: us,
        valid,
        to_union,
        touch,
        touch_at,
        cluster,
        cluster_of,
        member_valid,
        unite,
        retry,
        retried,
        retry_status,
        clock,
        ..
    } = s;
    let n = out.features.len();
    rank.clear();
    rank.resize(n, 0);
    for (i, &f) in (0u32..).zip(order.iter()) {
        rank[f as usize] = i;
    }
    by_row.clear();
    by_row.extend_from_slice(order);
    by_row.sort_unstable_by(|&a, &b| {
        cols.cmp_rows(a, b)
            .then(rank[a as usize].cmp(&rank[b as usize]))
    });
    shown.clear();
    shown.resize(n, false);
    groups.clear();
    pending.clear();
    alone.clear();
    to_union.clear();
    let (mut count, mut passed, mut fills, mut repaired) = (0, 0, 0, 0);
    for group in by_row.chunk_by(|&a, &b| cols.cmp_rows(a, b).is_eq()) {
        let first = group[0];
        shown[first as usize] = true;
        count += 1;
        if let Some(&fill) = group.iter().find(|&&f| is_square(out, f as usize, corners)) {
            out.features[first as usize] = out.features[fill as usize].clone();
            fills += 1;
            continue;
        }
        boxes.clear();
        boxes.extend(group.iter().map(|&f| bounds(out, f as usize)));
        touching(boxes, sweep, touched);
        touch.clear();
        touch_at.clear();
        for ((k, &f), &t) in (0u32..).zip(group).zip(touched.iter()) {
            if t {
                touch.push(f);
                touch_at.push(k);
            }
        }
        if !touch.is_empty() {
            clock.to(Phase::Union);
            clusters(out, touch, cluster, cluster_of, member_valid);
            clock.to(Phase::Merge);
        }
        let (a0, m0) = (alone.len() as u32, to_union.len() as u32);
        unite.clear();
        let mut c = 0;
        for ((k, &f), &t) in (0u32..).zip(group).zip(touched.iter()) {
            if t {
                to_union.push(f);
                unite.push((touch_at[cluster_of[c] as usize], f, member_valid[c]));
                c += 1;
            } else if feature_valid(out, f as usize, valid) {
                alone.push(f);
            } else {
                to_union.push(f);
                unite.push((k, f, false));
            }
        }
        let a1 = alone.len() as u32;
        if group.len() == 1 {
            if a1 > a0 {
                alone.truncate(a0 as usize);
                passed += 1;
                continue;
            }
            repaired += 1;
        }
        unite.sort_by_key(|u| u.0);
        let g0 = groups.groups.len() as u32;
        for run in unite.chunk_by(|a, b| a.0 == b.0) {
            if let [(_, f, true)] = run {
                alone.push(*f);
                continue;
            }
            let u0 = groups.rings.features.len() as u32;
            for &(_, f, _) in run {
                let polygons = copy_feature(out, f as usize, &mut groups.rings);
                groups.rings.features.push(polygons);
            }
            groups.groups.push(u0..groups.rings.features.len() as u32);
        }
        pending.push(Pending {
            first,
            unions: g0..groups.groups.len() as u32,
            kept: a0..a1,
            single: a1..alone.len() as u32,
            members: m0..to_union.len() as u32,
            redo: false,
        });
    }
    let check = rule.check_union;
    if !groups.groups.is_empty() {
        clock.to(Phase::Union);
        union(groups, check, Some(TILE_GRID), us, unioned, status);
        clock.to(Phase::Merge);
        counts[Counter::UnionCalls] += groups.groups.len() as u64;
        counts[Counter::UnionVertices] += groups.rings.xy.len() as u64;
    }
    retry.clear();
    for p in pending.iter_mut() {
        p.redo = p.needs_redo(groups, status);
        if !p.redo {
            continue;
        }
        let r0 = retry.rings.features.len() as u32;
        for &f in &to_union[span(&p.members)] {
            let polygons = copy_feature(out, f as usize, &mut retry.rings);
            retry.rings.features.push(polygons);
        }
        retry.groups.push(r0..retry.rings.features.len() as u32);
    }
    if !retry.groups.is_empty() {
        clock.to(Phase::Union);
        union(retry, check, Some(TILE_GRID), us, retried, retry_status);
        clock.to(Phase::Merge);
        counts[Counter::UnionFallbacks] += retry.groups.len() as u64;
        counts[Counter::UnionCalls] += retry.groups.len() as u64;
        counts[Counter::UnionVertices] += retry.rings.xy.len() as u64;
    }
    let (mut redone, mut through) = (0, 0);
    for p in pending.iter() {
        let p0 = out.polygons.len() as u32;
        let keep = if p.redo {
            if retry_status[redone] == Status::Failed {
                return Err(at.union_failed());
            }
            retry_status[redone].count(counts);
            copy_feature(retried, redone, out);
            redone += 1;
            span(&p.kept)
        } else {
            for g in span(&p.unions) {
                if status[g] == Status::Failed {
                    return Err(at.union_failed());
                }
                status[g].count(counts);
                copy_feature(unioned, g, out);
            }
            p.kept.start as usize..p.single.end as usize
        };
        through += keep.len() as u64;
        for &m in &alone[keep] {
            for q in out.features[m as usize].clone() {
                let rings = out.polygons[q as usize].clone();
                out.polygons.push(rings);
            }
        }
        let p1 = out.polygons.len() as u32;
        if p1 == p0 {
            shown[p.first as usize] = false;
        } else {
            out.features[p.first as usize] = p0..p1;
        }
    }
    order.retain(|&f| shown[f as usize]);
    counts[Counter::MergeFeaturesIn] += n as u64;
    counts[Counter::MergeGroups] += count;
    counts[Counter::MergePassThrough] += passed + through;
    counts[Counter::MergeFills] += fills;
    counts[Counter::FeaturesRepaired] += repaired;
    counts[Counter::MergeFeaturesOut] += order.len() as u64;
    Ok(())
}

fn touching(boxes: &[[i32; 4]], sweep: &mut Vec<u32>, touched: &mut Vec<bool>) {
    touched.clear();
    touched.resize(boxes.len(), false);
    sweep.clear();
    sweep.extend(0..boxes.len() as u32);
    sweep.sort_unstable_by_key(|&i| boxes[i as usize][0]);
    for (k, &i) in sweep.iter().enumerate() {
        let a = boxes[i as usize];
        for &j in &sweep[k + 1..] {
            let b = boxes[j as usize];
            if b[0] > a[2] {
                break;
            }
            if b[1] <= a[3] && a[1] <= b[3] {
                touched[i as usize] = true;
                touched[j as usize] = true;
            }
        }
    }
}
