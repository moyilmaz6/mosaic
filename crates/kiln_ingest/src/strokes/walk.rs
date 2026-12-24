use std::sync::atomic::{AtomicU32, Ordering};

use kiln_core::thread_cpu_s;
use rayon::prelude::*;

use super::prepare::on_border;
use super::{Ctx, NONE, SLICE};
use crate::rejoin::CutEnd;

// The strokes of one join cell: chains as (line << 1 | forward) with bounds per stroke.
#[derive(Default)]
pub(crate) struct Walked {
    entries: Vec<u32>,
    bounds: Vec<u32>,
}

impl Walked {
    fn new() -> Walked {
        Walked {
            entries: Vec::new(),
            bounds: vec![0],
        }
    }

    pub(crate) fn strokes(&self) -> usize {
        self.bounds.len() - 1
    }

    pub(crate) fn chain(&self, stroke: usize) -> &[u32] {
        &self.entries[self.bounds[stroke] as usize..self.bounds[stroke + 1] as usize]
    }

    fn append(&mut self, other: &Walked) {
        let at = self.entries.len() as u32;
        self.entries.extend_from_slice(&other.entries);
        self.bounds.extend(other.bounds[1..].iter().map(|b| at + b));
    }
}

// Ends of one class at one point: two join, more pair by straightest continuation under the limit, ties by id.
pub(super) fn pair_ends(
    c: &Ctx,
    ends: &[u128],
    first: u32,
    cos_limit: f64,
    timed: &(impl Fn(f64) + Sync),
) -> Vec<u32> {
    let node = |k: u128| k >> 32;
    let local = |k: u128| (k as u32) - 2 * first;
    let mut cuts = vec![0];
    while let Some(&at) = cuts.last().filter(|&&at| at < ends.len()) {
        let mut e = (at + SLICE).min(ends.len());
        while e < ends.len() && node(ends[e - 1]) == node(ends[e]) {
            e += 1;
        }
        cuts.push(e);
    }
    let partner: Vec<AtomicU32> = (0..ends.len()).map(|_| AtomicU32::new(NONE)).collect();
    let set = |a: u32, b: u32| {
        partner[a as usize].store(b, Ordering::Relaxed);
        partner[b as usize].store(a, Ordering::Relaxed);
    };
    let away = |e: u128| {
        let e = e as u32;
        let (block, j) = c.prep((e / 2) as usize);
        block.lines[j].away[(e % 2) as usize]
    };
    cuts.par_windows(2).for_each_init(
        || (Vec::new(), Vec::new()),
        |(pairs, mate), w| {
            let cpu = thread_cpu_s();
            for group in ends[w[0]..w[1]].chunk_by(|&a, &b| node(a) == node(b)) {
                let cos = |i: usize, j: usize| straightness(away(group[i]), away(group[j]));
                pair_group(group.len(), cos, cos_limit, pairs, mate);
                for (i, &m) in mate.iter().enumerate() {
                    if m != NONE && i < m as usize {
                        set(local(group[i]), local(group[m as usize]));
                    }
                }
            }
            timed(cpu);
        },
    );
    partner.into_iter().map(AtomicU32::into_inner).collect()
}

pub(crate) fn pair_group(
    n: usize,
    cos: impl Fn(usize, usize) -> f64,
    cos_limit: f64,
    pairs: &mut Vec<(f64, usize, usize)>,
    mate: &mut Vec<u32>,
) {
    mate.clear();
    mate.resize(n, NONE);
    if n == 2 {
        mate.copy_from_slice(&[1, 0]);
        return;
    }
    pairs.clear();
    for i in 0..n {
        for j in i + 1..n {
            let c = cos(i, j);
            if c > cos_limit {
                pairs.push((c, i, j));
            }
        }
    }
    pairs.sort_by(|x, y| y.0.total_cmp(&x.0).then((x.1, x.2).cmp(&(y.1, y.2))));
    for &(_, i, j) in pairs.iter() {
        if mate[i] == NONE && mate[j] == NONE {
            (mate[i], mate[j]) = (j as u32, i as u32);
        }
    }
}

pub(crate) fn straightness(a: [i32; 2], b: [i32; 2]) -> f64 {
    let ([ax, ay], [bx, by]) = (a.map(i64::from), b.map(i64::from));
    let dot = -(ax * bx + ay * by) as f64;
    let norms = ((ax * ax + ay * ay) as f64).sqrt() * ((bx * bx + by * by) as f64).sqrt();
    dot / norms
}

pub(crate) fn cut_ends(c: &Ctx, chain: &[u32]) -> [Option<CutEnd>; 2] {
    let terminal = |entry: u32, leaving: bool| {
        let l = (entry >> 1) as usize;
        let end = usize::from((entry & 1 == 1) == leaving);
        let at = c.end((2 * l + end) as u32);
        if !on_border(at, c.level) {
            return None;
        }
        let k = &c.keys[l];
        let window = c.chunks[k.chunk as usize].window(k.index as usize);
        let cut = if end == 0 {
            window[0] > 0.0
        } else {
            window[1] < 1.0
        };
        let (block, j) = c.prep(l);
        Some(CutEnd {
            at,
            line: [k.id_hi, k.id_lo],
            part: k.part,
            away: block.lines[j].away[end],
            end: end as u8 | if cut { CutEnd::CUT } else { 0 },
            ..CutEnd::default()
        })
    };
    [
        terminal(chain[0], false),
        terminal(chain[chain.len() - 1], true),
    ]
}

// Open strokes from the smaller end, closed ones forward from their smallest-id line.
pub(super) fn walk(c: &Ctx, first: u32, partner: &[u32], timed: &(impl Fn(f64) + Sync)) -> Walked {
    let lines = partner.len() / 2;
    let line = |l: u32| first + l;
    let follow = |entry: u32, out: &mut Vec<u32>| {
        let start = entry / 2;
        let mut e = entry;
        loop {
            let l = e / 2;
            out.push(line(l) << 1 | u32::from(e.is_multiple_of(2)));
            let next = partner[(e ^ 1) as usize];
            if next == NONE || next / 2 == start {
                return e ^ 1;
            }
            e = next;
        }
    };
    let terminal = |e: u32| {
        let k = &c.keys[(first + e / 2) as usize];
        (
            c.end(2 * first + e),
            k.id_hi,
            k.id_lo,
            k.part,
            k.piece,
            e % 2,
        )
    };
    let open: Vec<Walked> = (0..partner.len().div_ceil(SLICE))
        .into_par_iter()
        .map(|s| {
            let cpu = thread_cpu_s();
            let mut w = Walked::new();
            for e in (s * SLICE) as u32..((s + 1) * SLICE).min(partner.len()) as u32 {
                if partner[e as usize] != NONE {
                    continue;
                }
                let at = w.entries.len();
                let exit = follow(e, &mut w.entries);
                if exit < e {
                    w.entries.truncate(at);
                    continue;
                }
                if terminal(exit) < terminal(e) {
                    w.entries[at..].reverse();
                    w.entries[at..].iter_mut().for_each(|x| *x ^= 1);
                }
                w.bounds.push(w.entries.len() as u32);
            }
            timed(cpu);
            w
        })
        .collect();
    let cpu = thread_cpu_s();
    let mut w = Walked::new();
    w.entries.reserve(lines);
    for o in &open {
        w.append(o);
    }
    let mut seen = vec![false; lines];
    for &x in &w.entries {
        seen[((x >> 1) - first) as usize] = true;
    }
    for l in 0..lines {
        if !seen[l] {
            let at = w.entries.len();
            follow(2 * l as u32, &mut w.entries);
            for &x in &w.entries[at..] {
                seen[((x >> 1) - first) as usize] = true;
            }
            w.bounds.push(w.entries.len() as u32);
        }
    }
    timed(cpu);
    w
}
