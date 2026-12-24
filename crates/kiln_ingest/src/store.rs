use std::sync::atomic::Ordering;

use kiln_core::report::{Run, StageReport};
use kiln_core::{Budget, DatasetId, RemoveOnExit, usage};
use kiln_store::StoreBuilder;

use crate::clock::{Clock, StageTimes};
use crate::country::Countries;
use crate::held::{Held, Pass, held_bytes, held_groups, remove_dir, write_held_types};
use crate::land::Land;
use crate::plain::{map_plain, plain_bytes};
use crate::source::{OpenFile, Prefetcher};
use crate::{IngestCtx, Result, Shard, io_error, plan};

// Bytes of remote row groups read ahead of their readers, at most this share of the memory budget.
const PREFETCH_BYTES: u64 = 512 << 20;
const PREFETCH_SHARE: u64 = 8;

pub(crate) fn prefetch_bytes<'a>(
    memory: u64,
    mut files: impl Iterator<Item = &'a OpenFile>,
) -> u64 {
    if files.any(|f| f.http().is_some()) {
        PREFETCH_BYTES.min(memory / PREFETCH_SHARE)
    } else {
        0
    }
}

fn read_order(
    budget: &Budget,
    plan: &plan::IngestPlan,
    held: &[Held],
    plain: &[usize],
) -> Vec<(usize, usize)> {
    let jobs: Vec<(usize, usize)> = (0..held.len())
        .flat_map(|g| (0..held[g].rgs.len()).map(move |i| (g, i)))
        .collect();
    let costs: Vec<u64> = jobs
        .iter()
        .map(|&(g, i)| held_bytes(plan, &held[g], i))
        .collect();
    let shard_costs: Vec<u64> = plain
        .iter()
        .map(|&s| plain_bytes(plan, &plan.shards[s]))
        .collect();
    let mut held_rgs = budget.order(&costs).into_iter().map(|j| {
        let (g, i) = jobs[j];
        held[g].rgs[i]
    });
    let mut plain_rgs = budget.order(&shard_costs).into_iter().flat_map(|j| {
        let shard = &plan.shards[plain[j]];
        plan.files[shard.file].row_groups[shard.row_groups.clone()]
            .iter()
            .map(move |&rg| (shard.file, rg))
    });
    let mut order = Vec::new();
    loop {
        match (held_rgs.next(), plain_rgs.next()) {
            (None, None) => return order,
            (a, b) => order.extend(a.into_iter().chain(b)),
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum WriteJob {
    Main {
        group: usize,
        shard: usize,
        main: usize,
    },
    Line {
        group: usize,
        shard: usize,
    },
}

pub(crate) fn write_store(
    ctx: &IngestCtx,
    plan: &plan::IngestPlan,
    builder: &StoreBuilder,
    run: &Run,
) -> Result<(Vec<(DatasetId, Shard)>, StageTimes)> {
    let clock = Clock::new(plan.files.iter().map(|f| f.row_groups.len()).sum());
    let cpu_start = usage().cpu_s();
    let memory = ctx.opts.resources.memory_mb() << 20;
    let spill = ctx
        .opts
        .resources
        .work_dir
        .as_deref()
        .unwrap_or(&ctx.opts.store)
        .join(".spill");
    remove_dir(&spill)?;
    let _spill_guard = RemoveOnExit::new(spill.clone());
    std::fs::create_dir_all(&spill).map_err(io_error(&spill))?;
    let (held, is_held) = held_groups(ctx, plan, &spill)?;
    let plain: Vec<usize> = (0..plan.shards.len())
        .filter(|&s| !is_held[plan.shards[s].file])
        .collect();
    let reserved = prefetch_bytes(memory, plan.files.iter().map(|f| &f.open));
    let countries = ctx.countries.as_ref().map_or(0, Countries::bytes);
    let land = ctx.land.as_ref().map_or(0, Land::bytes);
    let budget = Budget::new(memory.saturating_sub(reserved + countries + land));
    let io = Prefetcher::new(
        read_order(&budget, plan, &held, &plain),
        |f| (&plan.files[f].open, &plan.files[f].mask),
        reserved,
    );
    let (plain, held_done) = std::thread::scope(|s| {
        let plain = s.spawn(|| {
            budget.each(
                &plain,
                |&i| plain_bytes(plan, &plan.shards[i]),
                |&i| map_plain(ctx, plan, builder, &clock, &io, &plan.shards[i]),
            )
        });
        let held_done = write_held_types(
            ctx,
            plan,
            builder,
            run,
            Pass {
                budget: &budget,
                clock: &clock,
                io: &io,
            },
            &held,
        );
        let plain = plain
            .join()
            .unwrap_or_else(|e| std::panic::resume_unwind(e));
        (plain, held_done)
    });
    let mut done = held_done?;
    done.extend(plain?.into_iter().flatten());
    done.sort_unstable_by(|a, b| (a.0, &a.1).cmp(&(b.0, &b.1)));

    let wall = clock.start.elapsed().as_secs_f64();
    let now = usage();
    let (cpu, peak) = (now.cpu_s(), now.peak_rss_bytes);
    let map_cpu = clock.map_cpu_ns.load(Ordering::Relaxed) as f64 * 1e-9;
    let (map_wall, map_peak) = clock.map_end.get().copied().unwrap_or((0.0, 0));
    let write_wall = clock
        .write_start
        .get()
        .map_or(0.0, |t| wall - t.duration_since(clock.start).as_secs_f64());
    let write_cpu = (cpu - cpu_start - map_cpu).max(0.0);
    run.add_stage(StageReport::measured(
        "ingest.map",
        map_wall,
        map_cpu,
        map_peak,
    ));
    run.add_stage(StageReport::measured(
        "ingest.write",
        write_wall,
        write_cpu,
        peak,
    ));
    let times = clock.into_times();
    Ok((done.into_iter().map(|(ds, _, r)| (ds, r)).collect(), times))
}
