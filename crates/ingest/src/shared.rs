use bytemuck::{Pod, Zeroable};
use kiln_core::{DatasetId, GRID_STEPS, KeepZoom, Pos, thread_cpu_s};
use kiln_settings::Limits;
use rayon::prelude::*;

use crate::chunk::Chunk;
use crate::map::{self, Raw, Shaper};
use crate::spill::{BUCKETS, Buckets, get_delta, get_var, put_delta, put_var};
use crate::{Clock, Result, Stage};

// One ring segment (a vertex to the next); u, w: `canon` of its ends in ring order.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub(crate) struct SegRec {
    pub u: u64,
    pub w: u64,
    pub rg: u32,
    pub part: u32,
    pub vertex: u32,
    pub _0: u32,
}

// A twin segment occurrence and its partner token.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub(crate) struct Mark {
    pub token: u64,
    pub rg: u32,
    pub vertex: u32,
}

// Under verify: a marked segment's canonical end points (a <= b) and its end keep-zooms, a's first.
#[derive(Clone, Copy, Pod, Zeroable)]
#[repr(C)]
pub(crate) struct VerRec {
    pub a: u64,
    pub b: u64,
    pub keep: [KeepZoom; 2],
    pub _0: u32,
}

// One occurrence in a run of equal keys, its end points canonical (a <= b); ring: rg << 32 | part.
#[derive(Clone, Copy)]
struct Occ {
    a: u64,
    b: u64,
    ring: u64,
    rg: u32,
    vertex: u32,
}

#[derive(Default)]
struct ShapeScratch {
    shaper: Shaper,
    tokens: Vec<u64>,
    keep: Vec<KeepZoom>,
}

// Every ring segment of row group `rg`'s raw rings into the bucket of its key.
pub(crate) fn spill_segments(raw: &Raw, rg: u32, segs: &Buckets) -> Result<()> {
    let mut by = vec![Vec::new(); BUCKETS];
    let mut start = 0;
    for (part, &end) in (0u32..).zip(&raw.ends) {
        for vertex in start..end - 1 {
            let v = vertex as usize;
            let (u, w) = (canon(raw.xy[v]), canon(raw.xy[v + 1]));
            by[bucket(u, w)].push(SegRec {
                u,
                w,
                rg,
                part,
                vertex,
                _0: 0,
            });
        }
        start = end;
    }
    let mut buf = Vec::new();
    for (b, recs) in by.iter().enumerate().filter(|(_, r)| !r.is_empty()) {
        buf.clear();
        put_segs(&mut buf, rg, recs);
        segs.append(b, &buf, recs.len() as u64)?;
    }
    Ok(())
}

// One row group's segments of a bucket, in vertex order: each one's vertex and part as steps from the one
// before, u as a step from the u before, w as a step from u.
fn put_segs(out: &mut Vec<u8>, rg: u32, recs: &[SegRec]) {
    put_var(out, u64::from(rg));
    put_var(out, recs.len() as u64);
    let (mut vertex, mut part, mut u) = (0, 0, 0);
    for s in recs {
        let step = u64::from(s.vertex - vertex) << 1;
        if s.part == part {
            put_var(out, step);
        } else {
            put_var(out, step | 1);
            put_var(out, u64::from(s.part - part));
        }
        put_pos(out, u, s.u);
        put_pos(out, s.u, s.w);
        (vertex, part, u) = (s.vertex, s.part, s.u);
    }
}

// The segments of a bucket's concatenated frames.
pub(crate) fn get_segs(mut bytes: &[u8]) -> Vec<SegRec> {
    let mut recs = Vec::new();
    while !bytes.is_empty() {
        let rg = get_var(&mut bytes) as u32;
        let n = get_var(&mut bytes) as usize;
        recs.reserve(n);
        let (mut vertex, mut part, mut u) = (0, 0, 0);
        for _ in 0..n {
            let step = get_var(&mut bytes);
            vertex += (step >> 1) as u32;
            if step & 1 == 1 {
                part += get_var(&mut bytes) as u32;
            }
            u = get_pos(&mut bytes, u);
            let w = get_pos(&mut bytes, u);
            recs.push(SegRec {
                u,
                w,
                rg,
                part,
                vertex,
                _0: 0,
            });
        }
    }
    recs
}

// Marks sorted by (rg, vertex): rg and vertex as steps, the token's high half as a step from rg.
pub(crate) fn put_marks(out: &mut Vec<u8>, marks: &[Mark]) {
    put_var(out, marks.len() as u64);
    let (mut rg, mut vertex) = (0, 0);
    for m in marks {
        if m.rg != rg {
            vertex = 0;
        }
        put_var(out, u64::from(m.rg - rg));
        put_var(out, u64::from(m.vertex - vertex));
        put_delta(out, m.rg, (m.token >> 32) as u32);
        put_var(out, m.token & 0xffff_ffff);
        (rg, vertex) = (m.rg, m.vertex);
    }
}

pub(crate) fn get_marks(mut bytes: &[u8], out: &mut Vec<Mark>) {
    let n = get_var(&mut bytes) as usize;
    out.reserve(n);
    let (mut rg, mut vertex) = (0, 0);
    for _ in 0..n {
        let step = get_var(&mut bytes) as u32;
        if step != 0 {
            vertex = 0;
        }
        rg += step;
        vertex += get_var(&mut bytes) as u32;
        let high = get_delta(&mut bytes, rg);
        let token = u64::from(high) << 32 | get_var(&mut bytes);
        out.push(Mark { token, rg, vertex });
    }
    debug_assert!(bytes.is_empty());
}

#[inline]
fn put_pos(out: &mut Vec<u8>, from: u64, to: u64) {
    put_delta(out, (from >> 32) as u32, (to >> 32) as u32);
    put_delta(out, from as u32, to as u32);
}

#[inline]
fn get_pos(bytes: &mut &[u8], from: u64) -> u64 {
    let x = get_delta(bytes, (from >> 32) as u32);
    u64::from(x) << 32 | u64::from(get_delta(bytes, from as u32))
}

// The marks of one bucket's twins, sorted by (rg, vertex): each set of equal segments from more than one ring.
pub(crate) fn twins(segs: &[SegRec]) -> Vec<Mark> {
    let mut keyed: Vec<(u64, u32)> = (0u32..)
        .zip(segs)
        .map(|(i, s)| (key(s.u, s.w), i))
        .collect();
    keyed.sort_unstable_by_key(|k| k.0);
    let (mut occ, mut rings, mut marks) = (Vec::new(), Vec::new(), Vec::new());
    for run in keyed.chunk_by(|x, y| x.0 == y.0).filter(|r| r.len() > 1) {
        occ.clear();
        occ.extend(run.iter().map(|&(_, i)| {
            let s = &segs[i as usize];
            Occ {
                a: s.u.min(s.w),
                b: s.u.max(s.w),
                ring: u64::from(s.rg) << 32 | u64::from(s.part),
                rg: s.rg,
                vertex: s.vertex,
            }
        }));
        occ.sort_unstable_by_key(|o: &Occ| (o.a, o.b, o.ring));
        for same in occ.chunk_by(|x, y| (x.a, x.b) == (y.a, y.b)) {
            if same[0].ring == same[same.len() - 1].ring {
                continue;
            }
            rings.clear();
            rings.extend(same.iter().map(|o| o.ring));
            rings.dedup();
            marks.extend(same.iter().map(|o| Mark {
                token: token(o.ring, &rings),
                rg: o.rg,
                vertex: o.vertex,
            }));
        }
    }
    marks.sort_unstable_by_key(|m| (m.rg, m.vertex));
    marks
}

// Shapes one shard's chunks (row groups from `first`) from its marks sorted by (rg, vertex); marked keep-zooms to `verify`.
pub(crate) fn shape(
    limits: &Limits,
    ds: DatasetId,
    first: usize,
    raws: Vec<(Chunk, Raw)>,
    marks: &[Mark],
    verify: Option<&Buckets>,
    clock: &Clock,
) -> Result<Vec<Chunk>> {
    let shaped: Vec<(Chunk, Vec<VerRec>)> = raws
        .into_par_iter()
        .enumerate()
        .map_init(ShapeScratch::default, |s, (i, (mut chunk, raw))| {
            let cpu = thread_cpu_s();
            let rg = (first + i) as u32;
            let mine = &marks[marks.partition_point(|m| m.rg < rg)..];
            let mine = &mine[..mine.partition_point(|m| m.rg == rg)];
            s.tokens.clear();
            s.tokens.resize(raw.xy.len(), 0);
            for m in mine {
                s.tokens[m.vertex as usize] = m.token;
            }
            s.keep.clear();
            if verify.is_some() {
                s.keep.reserve_exact(raw.xy.len());
            }
            map::shape_raw(
                limits,
                &mut chunk,
                &raw,
                &s.tokens,
                &mut s.shaper,
                verify.is_some().then_some(&mut s.keep),
            );
            let recs = match verify {
                Some(_) => mine
                    .iter()
                    .map(|m| {
                        let v = m.vertex as usize;
                        let (u, w) = (canon(raw.xy[v]), canon(raw.xy[v + 1]));
                        let (x, y) = (s.keep[v], s.keep[v + 1]);
                        VerRec {
                            a: u.min(w),
                            b: u.max(w),
                            keep: if u > w { [y, x] } else { [x, y] },
                            _0: 0,
                        }
                    })
                    .collect(),
                None => Vec::new(),
            };
            clock.cpu(ds, Stage::Shared, thread_cpu_s() - cpu);
            (chunk, recs)
        })
        .collect();
    if let Some(verify) = verify {
        let mut by = vec![Vec::new(); BUCKETS];
        for r in shaped.iter().flat_map(|s| &s.1) {
            by[bucket(r.a, r.b)].push(*r);
        }
        for (b, recs) in by.iter().enumerate().filter(|(_, r)| !r.is_empty()) {
            verify.append(b, bytemuck::cast_slice(recs), recs.len() as u64)?;
        }
    }
    Ok(shaped.into_iter().map(|s| s.0).collect())
}

// Occurrences of a twin segment whose keep-zooms differ from the segment's first.
pub(crate) fn mismatches(recs: &mut [VerRec]) -> u64 {
    recs.sort_unstable_by_key(|r| (r.a, r.b, r.keep));
    recs.chunk_by(|x, y| (x.a, x.b) == (y.a, y.b))
        .map(|same| same[1..].iter().filter(|r| r.keep != same[0].keep).count() as u64)
        .sum()
}

const SINGLE_MAX: u64 = 1 << 63;

// The other ring's ordinal + 1 for one partner; a hash of the sorted others, top bit set, for more.
#[inline]
fn token(own: u64, rings: &[u64]) -> u64 {
    if let &[x, y] = rings {
        return if x == own { y + 1 } else { x + 1 };
    }
    rings
        .iter()
        .filter(|&&r| r != own)
        .fold(K0, |h, &r| fold(h ^ r, K1))
        | SINGLE_MAX
}

// x wrapped so the east edge meets the west edge, then y.
#[inline]
fn canon(p: Pos) -> u64 {
    u64::from(p[0] % GRID_STEPS) << 32 | u64::from(p[1])
}

const K0: u64 = 0x243f_6a88_85a3_08d3;
const K1: u64 = 0x1319_8a2e_0370_7344;
const K2: u64 = 0xa409_3822_299f_31d1;

#[inline]
fn fold(x: u64, y: u64) -> u64 {
    let m = u128::from(x) * u128::from(y);
    m as u64 ^ (m >> 64) as u64
}

// The key of the segment between canonical end points `u` and `w`, either way round.
#[inline]
fn key(u: u64, w: u64) -> u64 {
    fold(fold(u.min(w) ^ K0, K1) ^ u.max(w), K2)
}

#[inline]
fn bucket(u: u64, w: u64) -> usize {
    (key(u, w) >> (64 - BUCKETS.trailing_zeros())) as usize
}
