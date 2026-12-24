use std::collections::BTreeMap;
use std::ops::Range;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use kiln_core::report::Run;
use kiln_core::{Budget, Counter, Counts, DataType, DatasetId, GeomKind, thread_cpu_s};
use kiln_store::StoreBuilder;
use rayon::prelude::*;

use crate::chunk::{Chunk, LineChunk};
use crate::clock::{Clock, Stage};
use crate::plain::write_plain;
use crate::rejoin::CutEnd;
use crate::shared::{Mark, SegRec, VerRec};
use crate::source::Prefetcher;
use crate::spill::{BUCKETS, Buckets, Frame, Frames};
use crate::store::WriteJob;
use crate::strokes::LineShard;
use crate::{
    IngestCtx, IngestError, Result, Shard, centre, io_error, map, plan, rejoin, shared, strokes,
};

// Peak bytes a held row-group job holds per estimated raw vertex (map::vertices_in).
const HELD_BYTES_PER_VERTEX: u64 = 64;
const SEG_BYTES: u64 = size_of::<SegRec>() as u64;
const VER_BYTES: u64 = size_of::<VerRec>() as u64;

pub(crate) fn held_bytes(plan: &plan::IngestPlan, h: &Held, index: usize) -> u64 {
    let (f, rg) = h.rgs[index];
    map::vertices_in(&plan.files[f], rg) * HELD_BYTES_PER_VERTEX
}

// The files of one type with a shared polygon or a line dataset, each row group mapped once into work files.
pub(crate) struct Held<'p> {
    mains: &'p [plan::MappedDataset],
    line: Option<&'p plan::LineDataset>,
    // The main whose rings share stretches.
    shared: Option<usize>,
    // Group numbering: (plan file, row group), files in plan order.
    pub(crate) rgs: Vec<(usize, usize)>,
    // The main datasets' shards: name and range of group numbering.
    shards: Vec<(&'p str, Range<usize>)>,
    chunks: Frames,
    lines: Frames,
    marks: Frames,
    segs: Option<Buckets>,
    verify: Option<Buckets>,
    lines_read: AtomicU64,
    // Points some ring of the main dataset passes more than once.
    touches: Mutex<Vec<u64>>,
    centre: Mutex<centre::Tally>,
    cut_ends: Mutex<BTreeMap<DatasetId, Vec<CutEnd>>>,
}

impl Held<'_> {
    fn shared_id(&self) -> DatasetId {
        self.mains[self.shared.expect("a shared group has a shared main")].id
    }
}

// joins: its lines' (join cell, vertices); counts: its line dataset's, reported once.
#[derive(Default)]
struct HeldRg {
    chunks: Vec<(Frame, u64)>,
    lines: Option<Frame>,
    lines_bytes: u64,
    joins: Vec<(u32, u64)>,
    counts: Counts,
}

pub(crate) struct Pass<'a> {
    pub(crate) budget: &'a Budget,
    pub(crate) clock: &'a Clock,
    pub(crate) io: &'a Prefetcher,
}

pub(crate) fn write_held_types(
    ctx: &IngestCtx,
    plan: &plan::IngestPlan,
    builder: &StoreBuilder,
    run: &Run,
    pass: Pass,
    held: &[Held],
) -> Result<Vec<(DatasetId, String, Shard)>> {
    let Pass { budget, clock, io } = pass;
    let mut done: Vec<(DatasetId, String, Shard)> = Vec::new();
    let mut per_ds = BTreeMap::<DatasetId, Counts>::new();
    let jobs: Vec<(usize, usize)> = (0..held.len())
        .flat_map(|g| (0..held[g].rgs.len()).map(move |i| (g, i)))
        .collect();
    let stage = run.stage("ingest.held.map");
    let mapped = budget.each_with(
        &jobs,
        |&(g, i)| held_bytes(plan, &held[g], i),
        map::Scratch::default,
        |s, &(g, i)| map_held(ctx, plan, &held[g], i, s, clock, io),
    )?;
    let mut rgs: Vec<Vec<HeldRg>> = held
        .iter()
        .map(|h| Vec::with_capacity(h.rgs.len()))
        .collect();
    for (&(g, _), r) in jobs.iter().zip(mapped) {
        if let Some(l) = held[g].line {
            *per_ds.entry(l.ds.id).or_default() += &r.counts;
        }
        rgs[g].push(r);
    }
    drop(stage);

    let stage = run.stage("ingest.held.twins");
    let twin_jobs: Vec<(usize, usize)> = (0..held.len())
        .filter(|&g| held[g].segs.is_some())
        .flat_map(|g| (0..BUCKETS).map(move |b| (g, b)))
        .collect();
    let touches: Vec<shared::Touches> = held
        .iter()
        .map(|h| {
            let mut t = h.touches.lock().unwrap_or_else(PoisonError::into_inner);
            shared::Touches::new(std::mem::take(&mut *t))
        })
        .collect();
    let twinned = budget.each(
        &twin_jobs,
        |&(g, b)| held[g].segs.as_ref().map_or(0, |s| s.records(b)) * SEG_BYTES * 3,
        |&(g, b)| twin_bucket(&held[g], b, &touches[g], clock),
    )?;
    let mut marks: Vec<Vec<Vec<Frame>>> = held
        .iter()
        .map(|h| vec![Vec::new(); h.shards.len()])
        .collect();
    for (&(g, _), (n, frames)) in twin_jobs.iter().zip(twinned) {
        per_ds.entry(held[g].shared_id()).or_default()[Counter::SharedSegments] += n;
        for (shard, f) in frames {
            marks[g][shard].push(f);
        }
    }
    drop(stage);

    let stage = run.stage("ingest.held.write");
    let shard_bytes = ctx.opts.settings.store.shard_bytes;
    let cuts: Vec<Vec<LineShard>> = held
        .iter()
        .zip(&rgs)
        .map(|(h, rgs)| match h.line {
            Some(_) => {
                let hists: Vec<&[(u32, u64)]> = rgs.iter().map(|r| r.joins.as_slice()).collect();
                strokes::cut(&hists, shard_bytes)
            }
            None => Vec::new(),
        })
        .collect();
    let mut write_jobs = Vec::new();
    for (group, h) in held.iter().enumerate() {
        for main in 0..h.mains.len() {
            write_jobs.extend((0..h.shards.len()).map(|shard| WriteJob::Main {
                group,
                shard,
                main,
            }));
        }
        write_jobs.extend((0..cuts[group].len()).map(|shard| WriteJob::Line { group, shard }));
    }
    let written = budget.each(
        &write_jobs,
        |&job| match job {
            WriteJob::Main { group, shard, main } => {
                let range = held[group].shards[shard].1.clone();
                rgs[group][range]
                    .iter()
                    .map(|r| r.chunks[main].1)
                    .sum::<u64>()
                    * 4
            }
            WriteJob::Line { group, shard } => {
                let s = &cuts[group][shard];
                s.vertices * strokes::BYTES_PER_VERTEX
                    + s.rgs
                        .iter()
                        .map(|&i| rgs[group][i].lines_bytes)
                        .sum::<u64>()
            }
        },
        |&job| match job {
            WriteJob::Main { group, shard, main } => write_held(
                ctx,
                builder,
                clock,
                &held[group],
                &rgs[group],
                &marks[group][shard],
                Slot { shard, main },
            )
            .map(|w| vec![w]),
            WriteJob::Line { group, shard } => write_lines(
                ctx,
                builder,
                clock,
                &held[group],
                &rgs[group],
                &cuts[group],
                shard,
            ),
        },
    )?;
    done.extend(written.into_iter().flatten());
    drop(stage);

    let stage = run.stage("ingest.held.chain");
    let limits = &ctx.opts.settings.limits;
    let cos_limit = kiln_math::cos(limits.stroke_max_deflection_deg.to_radians());
    let at: BTreeMap<(DatasetId, String), usize> = (0..done.len())
        .map(|i| ((done[i].0, done[i].1.clone()), i))
        .collect();
    for (g, h) in held.iter().enumerate() {
        let ends = std::mem::take(&mut *h.cut_ends.lock().unwrap_or_else(PoisonError::into_inner));
        for (id, mut ends) in ends {
            let start = Instant::now();
            let r = rejoin::rejoin(&mut ends, cos_limit);
            for (shard, base, delta) in rejoin::patch(builder, id, &cuts[g], &r)? {
                let (_, _, (_, entry, check)) =
                    &mut done[at[&(id, cuts[g][shard as usize].name.clone())]];
                entry.as_mut().expect("a patched shard was written").base = base;
                *check = check.wrapping_add(delta);
            }
            let cut = per_ds.get(&id.source()).map_or(0, |c| c[Counter::LineCuts]);
            let counts = per_ds.entry(id).or_default();
            counts[Counter::StrokesRejoined] += r.rejoined;
            counts[Counter::LineBorderEnds] += r.unpaired;
            run.add_note(format!(
                "{id}: {cut} join-cell cuts, {} strokes rejoined, {} border ends unpaired; rejoin {:.3} s",
                r.rejoined,
                r.unpaired,
                start.elapsed().as_secs_f64()
            ));
        }
    }
    drop(stage);

    let stage = run.stage("ingest.held.verify");
    let verify_jobs: Vec<(usize, usize)> = (0..held.len())
        .filter(|&g| held[g].verify.is_some())
        .flat_map(|g| (0..BUCKETS).map(move |b| (g, b)))
        .collect();
    let checked = budget.each(
        &verify_jobs,
        |&(g, b)| held[g].verify.as_ref().map_or(0, |v| v.records(b)) * VER_BYTES,
        |&(g, b)| -> Result<u64> {
            let bytes = held[g]
                .verify
                .as_ref()
                .expect("a verify job has records")
                .read(b)?;
            let mut recs = vec![bytemuck::Zeroable::zeroed(); bytes.len() / VER_BYTES as usize];
            bytemuck::cast_slice_mut::<VerRec, u8>(&mut recs).copy_from_slice(&bytes);
            Ok(shared::mismatches(&mut recs))
        },
    )?;
    let mut mismatches = vec![0u64; held.len()];
    for (&(g, _), n) in verify_jobs.iter().zip(checked) {
        mismatches[g] += n;
    }
    for (g, h) in held.iter().enumerate().filter(|(_, h)| h.verify.is_some()) {
        let id = h.shared_id();
        let counts = per_ds.entry(id).or_default();
        counts[Counter::SharedMismatches] = mismatches[g];
        let line = format!(
            "{id}: {} twin segments, {} keep-zoom mismatches",
            counts[Counter::SharedSegments],
            mismatches[g]
        );
        if mismatches[g] > 0 {
            return Err(IngestError::Verify(line));
        }
        run.add_note(format!("verify {line}"));
    }
    drop(stage);
    for (g, h) in held.iter().enumerate() {
        let Some(l) = h.line else { continue };
        let id = l.ds.id;
        let vertices_in = per_ds.get(&id).map_or(0, |c| c[Counter::LineVerticesIn]);
        let cpu = clock.seconds(id, Stage::Strokes);
        run.add_note(format!(
            "{id}: {vertices_in} line vertices; strokes {cpu:.3} CPU s, {:.0} ns per line vertex",
            cpu * 1e9 / vertices_in.max(1) as f64
        ));
        let read = h.lines_read.load(Ordering::Relaxed);
        let total: u64 = rgs[g].iter().filter_map(|r| r.lines).map(|f| f.len).sum();
        run.add_note(format!(
            "{id}: line frames read {read} of {total} bytes ({:.2}x)",
            read as f64 / total.max(1) as f64
        ));
        if let Some(plan) = &l.centre {
            let tally = h.centre.lock().unwrap_or_else(PoisonError::into_inner);
            for (class, t) in &tally.0 {
                let zooms: Vec<String> = t.zooms.iter().map(|(z, n)| format!("z{z} {n}")).collect();
                run.add_note(format!(
                    "{}: {class}: {} stretches, {:.1} of {:.1} km one-way matched ({:.0}%); split zoom {}",
                    plan.id,
                    t.runs,
                    t.matched_m / 1000.0,
                    t.oneway_m / 1000.0,
                    100.0 * t.matched_m / t.oneway_m.max(1.0),
                    zooms.join(", ")
                ));
            }
        }
    }
    done.extend(
        per_ds
            .into_iter()
            .map(|(ds, c)| (ds, String::new(), (c, None, 0))),
    );
    Ok(done)
}

pub(crate) fn remove_dir(dir: &Path) -> Result<()> {
    match std::fs::remove_dir_all(dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(io_error(dir)(e)),
        _ => Ok(()),
    }
}

// The held types in type order, their work files in `spill`; and per plan file whether it is held.
pub(crate) fn held_groups<'p>(
    ctx: &IngestCtx,
    plan: &'p plan::IngestPlan,
    spill: &Path,
) -> Result<(Vec<Held<'p>>, Vec<bool>)> {
    let limits = &ctx.opts.settings.limits;
    let shared_main = |file: &plan::PlannedFile| {
        file.mains
            .iter()
            .position(|d| d.id.kind == GeomKind::Polygon && limits.shared_stretches.contains(&d.id))
    };
    let mut groups = BTreeMap::<DataType, Vec<usize>>::new();
    let mut is_held = vec![false; plan.files.len()];
    for (f, file) in plan.files.iter().enumerate() {
        if file.line.is_some() || shared_main(file).is_some() {
            groups.entry(file.open.file.ty).or_default().push(f);
            is_held[f] = true;
        }
    }
    let held = groups
        .into_values()
        .enumerate()
        .map(|(g, files)| {
            let first = &plan.files[files[0]];
            let shared = shared_main(first);
            let mut rgs = Vec::new();
            let mut at = BTreeMap::new();
            for &f in &files {
                at.insert(f, rgs.len());
                rgs.extend(plan.files[f].row_groups.iter().map(|&rg| (f, rg)));
            }
            let shards = plan
                .shards
                .iter()
                .filter_map(|s| {
                    let at = at.get(&s.file)?;
                    Some((
                        s.name.as_str(),
                        at + s.row_groups.start..at + s.row_groups.end,
                    ))
                })
                .collect();
            let path = |what: &str| spill.join(format!("{g}.{what}"));
            Ok(Held {
                mains: &first.mains,
                line: first.line.as_ref(),
                shared,
                rgs,
                shards,
                chunks: Frames::create(&path("chunks"))?,
                lines: Frames::create(&path("lines"))?,
                marks: Frames::create(&path("marks"))?,
                segs: shared.map(|_| Buckets::create(&path("segs"))).transpose()?,
                lines_read: AtomicU64::new(0),
                touches: Mutex::default(),
                centre: Mutex::default(),
                cut_ends: Mutex::default(),
                verify: shared
                    .filter(|_| ctx.opts.verify)
                    .map(|_| Buckets::create(&path("verify")))
                    .transpose()?,
            })
        })
        .collect::<Result<_>>()?;
    Ok((held, is_held))
}

// One held row group read once: its main chunks and line records into the work files, its ring segments into buckets.
fn map_held(
    ctx: &IngestCtx,
    plan: &plan::IngestPlan,
    h: &Held,
    index: usize,
    s: &mut map::Scratch,
    clock: &Clock,
    io: &Prefetcher,
) -> Result<HeldRg> {
    let (f, rg) = h.rgs[index];
    let file = &plan.files[f];
    let fetched = io.take(f, rg)?;
    let cpu = thread_cpu_s();
    let map::Mapped { chunks, raw, lines } =
        map::map_row_group(ctx, file, rg, fetched, s, h.shared.is_some())?;
    clock.mapped(file.lead(), thread_cpu_s() - cpu);
    let mut out = HeldRg::default();
    if let Some(segs) = &h.segs {
        let cpu = thread_cpu_s();
        let touches = shared::spill_segments(&raw, index as u32, segs)?;
        if !touches.is_empty() {
            h.touches
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .extend(touches);
        }
        clock.cpu(h.shared_id(), Stage::Shared, thread_cpu_s() - cpu);
    }
    let mut buf = Vec::new();
    for (main, chunk) in chunks.iter().enumerate() {
        let raw = (h.shared == Some(main)).then_some(&raw);
        buf.clear();
        chunk.encode(raw, &mut buf);
        let bytes = chunk.bytes() + raw.map_or(0, map::Raw::bytes);
        out.chunks.push((h.chunks.append(&buf)?, bytes));
    }
    drop((chunks, raw));
    if let Some(lc) = lines {
        out.counts += &lc.counts;
        if !lc.lines.is_empty() {
            out.joins = strokes::histogram(&lc);
            buf.clear();
            lc.encode(&mut buf);
            out.lines = Some(h.lines.append(&buf)?);
            out.lines_bytes = lc.bytes();
        }
    }
    Ok(out)
}

fn twin_bucket(
    h: &Held,
    b: usize,
    touches: &shared::Touches,
    clock: &Clock,
) -> Result<(u64, Vec<(usize, Frame)>)> {
    let bytes = h
        .segs
        .as_ref()
        .expect("a shared group has segments")
        .read(b)?;
    let cpu = thread_cpu_s();
    let segs = shared::get_segs(&bytes);
    drop(bytes);
    let (twins, marks) = shared::twins(&segs, touches);
    drop(segs);
    clock.cpu(h.shared_id(), Stage::Shared, thread_cpu_s() - cpu);
    let shard_of = |m: &Mark| h.shards.partition_point(|(_, r)| r.end <= m.rg as usize);
    let (mut out, mut buf) = (Vec::new(), Vec::new());
    for run in marks.chunk_by(|x, y| shard_of(x) == shard_of(y)) {
        buf.clear();
        shared::put_marks(&mut buf, run);
        out.push((shard_of(&run[0]), h.marks.append(&buf)?));
    }
    Ok((twins, out))
}

struct Slot {
    shard: usize,
    main: usize,
}

// One shard of a held type's main dataset: its chunks decoded, shaped from its marks when shared, and written.
fn write_held(
    ctx: &IngestCtx,
    builder: &StoreBuilder,
    clock: &Clock,
    h: &Held,
    rgs: &[HeldRg],
    marks: &[Frame],
    slot: Slot,
) -> Result<(DatasetId, String, Shard)> {
    let Slot { shard, main } = slot;
    clock.write_start.get_or_init(Instant::now);
    let (name, range) = &h.shards[shard];
    let ds = &h.mains[main];
    let raws = rgs[range.clone()]
        .par_iter()
        .map(|r| Ok(Chunk::decode(&h.chunks.read(r.chunks[main].0)?)))
        .collect::<Result<Vec<_>>>()?;
    let chunks = if h.shared == Some(main) {
        let mut all: Vec<Mark> = Vec::new();
        for &f in marks {
            shared::get_marks(&h.marks.read(f)?, &mut all);
        }
        all.sort_unstable_by_key(|m| (m.rg, m.vertex));
        let limits = &ctx.opts.settings.limits;
        shared::shape(
            limits,
            ds,
            range.start,
            raws,
            &all,
            h.verify.as_ref(),
            clock,
        )?
    } else {
        raws.into_iter().map(|(c, _)| c).collect()
    };
    let w = write_plain(ctx, builder, clock, ds, name, &chunks)?;
    Ok((ds.id, (*name).to_owned(), w))
}

fn write_lines(
    ctx: &IngestCtx,
    builder: &StoreBuilder,
    clock: &Clock,
    h: &Held,
    rgs: &[HeldRg],
    shards: &[LineShard],
    shard: usize,
) -> Result<Vec<(DatasetId, String, Shard)>> {
    clock.write_start.get_or_init(Instant::now);
    let s = &shards[shard];
    let l = h.line.expect("a line shard has a line dataset");
    let chunks = s
        .rgs
        .par_iter()
        .map(|&i| {
            let f = rgs[i].lines.expect("a row group with join cells has lines");
            h.lines_read.fetch_add(f.len, Ordering::Relaxed);
            Ok(LineChunk::decode(&h.lines.read(f)?))
        })
        .collect::<Result<Vec<_>>>()?;
    let strokes::Written {
        shards,
        tally,
        cut_ends,
    } = strokes::run(ctx, l, chunks, s.joins.clone(), &s.name, builder, clock)?;
    if let Some(tally) = tally {
        h.centre
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .add(&tally);
    }
    let mut held = h.cut_ends.lock().unwrap_or_else(PoisonError::into_inner);
    for (id, ends) in cut_ends {
        let ends = ends.into_iter().map(|e| CutEnd {
            shard: shard as u32,
            ..e
        });
        held.entry(id).or_default().extend(ends);
    }
    drop(held);
    Ok(shards
        .into_iter()
        .map(|(id, w)| (id, s.name.clone(), w))
        .collect())
}
