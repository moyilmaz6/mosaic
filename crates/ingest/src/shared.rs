use std::ops::Range;

use kiln_core::report::Run;
use kiln_core::{Counter, Counts, GRID_STEPS, KeepZoom, Pos, thread_cpu_s};
use kiln_store::{ShardEntry, StoreBuilder};
use rayon::prelude::*;

use crate::chunk::Chunk;
use crate::map::{self, Raw, Scratch, Shaper};
use crate::plan::{IngestPlan, PlannedShard};
use crate::{Clock, IngestCtx, IngestError, Result, write};

pub(crate) type Shard = (Counts, Option<ShardEntry>, u128);

// Peak bytes a shared dataset in flight holds per estimated raw vertex (map::vertices_in); Paris division_area: 53, 67 under verify.
pub(crate) const BYTES_PER_VERTEX: u64 = 72;

// One ring segment (a vertex to the next) of a bucket; key: hash of its undirected, wrapped end points.
#[derive(Clone, Copy)]
struct Seg {
    key: u64,
    chunk: u32,
    vertex: u32,
}

// A twin segment occurrence and its partner token.
#[derive(Clone, Copy)]
struct Mark {
    token: u64,
    chunk: u32,
    vertex: u32,
}

struct RawChunk {
    chunk: Chunk,
    raw: Raw,
    // Start vertices of the chunk's segments grouped by bucket; bucket b ends at ends[b].
    order: Vec<u32>,
    ends: Vec<u32>,
    // Under verify: the keep-zoom of every raw vertex.
    keep: Vec<KeepZoom>,
}

impl RawChunk {
    fn bucket(&self, b: usize) -> &[u32] {
        let start = if b == 0 { 0 } else { self.ends[b - 1] as usize };
        &self.order[start..self.ends[b] as usize]
    }
}

// One occurrence in a run of equal keys, its end points canonical (a <= b); ring: chunk << 32 | part; flip: the ring runs b to a.
#[derive(Clone, Copy)]
struct Occ {
    a: u64,
    b: u64,
    ring: u64,
    chunk: u32,
    vertex: u32,
    flip: bool,
}

#[derive(Default)]
struct Group {
    segs: Vec<Seg>,
    occ: Vec<Occ>,
    rings: Vec<u64>,
}

#[derive(Default)]
struct ShapeScratch {
    shaper: Shaper,
    tokens: Vec<u64>,
}

// Maps a whole shared dataset, finds the junctions of every ring across all of it, then simplifies each shared border once and writes the shards.
pub(crate) fn run<'p>(
    ctx: &IngestCtx,
    plan: &'p IngestPlan,
    shards: &[&'p PlannedShard],
    builder: &StoreBuilder,
    clock: &Clock,
    report: &Run,
) -> Result<Vec<(&'p str, Shard)>> {
    let Some(first) = shards.first() else {
        return Ok(Vec::new());
    };
    let ds = &plan.files[first.file].dataset;
    let verify = ctx.opts.verify;
    let mut jobs = Vec::new();
    let mut bounds: Vec<Range<usize>> = Vec::with_capacity(shards.len());
    for shard in shards {
        let file = &plan.files[shard.file];
        let start = jobs.len();
        jobs.extend(
            file.row_groups[shard.row_groups.clone()]
                .iter()
                .map(|&rg| (file, rg)),
        );
        bounds.push(start..jobs.len());
    }
    let threads = rayon::current_num_threads();
    let bits = (threads.next_power_of_two().trailing_zeros() + 4).clamp(4, 12);

    let mut raws: Vec<RawChunk> = jobs
        .par_iter()
        .map_init(
            || (Scratch::default(), Vec::new()),
            |(s, scratch), &(file, rg)| {
                let cpu = thread_cpu_s();
                let (chunk, raw) = map::map_raw(ctx, file, rg, s)?;
                let (order, ends) = segments(&raw, bits, scratch);
                clock.mapped(thread_cpu_s() - cpu);
                Ok(RawChunk {
                    chunk,
                    raw,
                    order,
                    ends,
                    keep: Vec::new(),
                })
            },
        )
        .collect::<Result<_>>()?;

    let buckets: Vec<Vec<Mark>> = (0..1usize << bits)
        .into_par_iter()
        .map_init(Group::default, |g, b| {
            let cpu = thread_cpu_s();
            let mut marks = Vec::new();
            twins(&raws, b, g, |occ, rings| {
                marks.extend(occ.iter().map(|o| Mark {
                    token: token(o.ring, rings),
                    chunk: o.chunk,
                    vertex: o.vertex,
                }));
            });
            marks.sort_unstable_by_key(|m| m.chunk);
            clock.cpu(thread_cpu_s() - cpu);
            marks
        })
        .collect();
    let mut counts = Counts::default();
    counts[Counter::SharedSegments] = buckets.iter().map(|m| m.len() as u64).sum();

    let limits = &ctx.settings.limits;
    raws.par_iter_mut()
        .enumerate()
        .for_each_init(ShapeScratch::default, |s, (c, r)| {
            let cpu = thread_cpu_s();
            let RawChunk {
                chunk,
                raw,
                order,
                keep,
                ..
            } = r;
            if !verify {
                *order = Vec::new();
            }
            s.tokens.clear();
            s.tokens.resize(raw.xy.len(), 0);
            for marks in &buckets {
                let lo = marks.partition_point(|m| (m.chunk as usize) < c);
                for m in marks[lo..].iter().take_while(|m| m.chunk as usize == c) {
                    s.tokens[m.vertex as usize] = m.token;
                }
            }
            if verify {
                keep.reserve_exact(raw.xy.len());
            }
            map::shape_raw(
                limits,
                chunk,
                raw,
                &s.tokens,
                &mut s.shaper,
                verify.then_some(keep),
            );
            if !verify {
                *raw = Raw::default();
            }
            clock.cpu(thread_cpu_s() - cpu);
        });
    drop(buckets);

    if verify {
        let mismatches: u64 = (0..1usize << bits)
            .into_par_iter()
            .map_init(Group::default, |g, b| {
                let mut n = 0;
                twins(&raws, b, g, |occ, _| {
                    let at = |o: &Occ| {
                        let keep = &raws[o.chunk as usize].keep;
                        let v = o.vertex as usize;
                        let (x, y) = (keep[v], keep[v + 1]);
                        if o.flip { (y, x) } else { (x, y) }
                    };
                    let first = at(&occ[0]);
                    n += occ[1..].iter().filter(|o| at(o) != first).count() as u64;
                });
                n
            })
            .sum();
        counts[Counter::SharedMismatches] = mismatches;
        let line = format!(
            "{}: {} twin segments, {mismatches} keep-zoom mismatches",
            ds.id,
            counts[Counter::SharedSegments]
        );
        if mismatches > 0 {
            return Err(IngestError::Verify(line));
        }
        report.add_note(format!("verify {line}"));
    }

    let chunks: Vec<Chunk> = raws.into_iter().map(|r| r.chunk).collect();
    clock.write_start.get_or_init(std::time::Instant::now);
    let mut out = bounds
        .par_iter()
        .zip(shards)
        .map(|(range, shard)| {
            let chunks = &chunks[range.clone()];
            let w = write::write_shard(builder, ds, &shard.name, chunks, verify)?;
            let mut c = w.counts;
            chunks.iter().for_each(|chunk| c += &chunk.counts);
            Ok((shard.name.as_str(), (c, w.entry, w.check)))
        })
        .collect::<Result<Vec<_>>>()?;
    if let Some((_, (c, _, _))) = out.first_mut() {
        *c += &counts;
    }
    Ok(out)
}

// Start vertices of the chunk's segments, grouped by the top `bits` of their keys, and the group ends.
fn segments(raw: &Raw, bits: u32, scratch: &mut Vec<(u32, u32)>) -> (Vec<u32>, Vec<u32>) {
    let shift = 64 - bits;
    let mut ends = vec![0u32; 1 << bits];
    scratch.clear();
    let mut start = 0;
    for &end in &raw.ends {
        for v in start..end - 1 {
            let b = (key_at(&raw.xy, v as usize) >> shift) as u32;
            ends[b as usize] += 1;
            scratch.push((v, b));
        }
        start = end;
    }
    let mut at = 0;
    for e in &mut ends {
        (*e, at) = (at, at + *e);
    }
    let mut order = vec![0; scratch.len()];
    for &(v, b) in scratch.iter() {
        let e = &mut ends[b as usize];
        order[*e as usize] = v;
        *e += 1;
    }
    (order, ends)
}

// Calls `f` for each set of equal segments of bucket `b` from more than one ring: the occurrences sorted by ring, and the distinct rings.
fn twins(raws: &[RawChunk], b: usize, g: &mut Group, mut f: impl FnMut(&[Occ], &[u64])) {
    let Group { segs, occ, rings } = g;
    segs.clear();
    for (chunk, r) in (0u32..).zip(raws) {
        segs.extend(r.bucket(b).iter().map(|&vertex| Seg {
            key: key_at(&r.raw.xy, vertex as usize),
            chunk,
            vertex,
        }));
    }
    segs.sort_unstable_by_key(|s| s.key);
    for run in segs.chunk_by(|x, y| x.key == y.key).filter(|r| r.len() > 1) {
        occ.clear();
        occ.extend(run.iter().map(|s| {
            let raw = &raws[s.chunk as usize].raw;
            let v = s.vertex as usize;
            let (u, w) = (canon(raw.xy[v]), canon(raw.xy[v + 1]));
            let part = raw.ends.partition_point(|&e| e as usize <= v) as u64;
            Occ {
                a: u.min(w),
                b: u.max(w),
                ring: u64::from(s.chunk) << 32 | part,
                chunk: s.chunk,
                vertex: s.vertex,
                flip: u > w,
            }
        }));
        occ.sort_unstable_by_key(|o| (o.a, o.b, o.ring));
        for same in occ.chunk_by(|x, y| (x.a, x.b) == (y.a, y.b)) {
            if same[0].ring == same[same.len() - 1].ring {
                continue;
            }
            rings.clear();
            rings.extend(same.iter().map(|o| o.ring));
            rings.dedup();
            f(same, rings);
        }
    }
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

// The key of the segment from vertex `v` to the next.
#[inline]
fn key_at(xy: &[Pos], v: usize) -> u64 {
    let (u, w) = (canon(xy[v]), canon(xy[v + 1]));
    fold(fold(u.min(w) ^ K0, K1) ^ u.max(w), K2)
}
