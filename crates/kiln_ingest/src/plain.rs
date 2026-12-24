use std::time::Instant;

use kiln_core::DatasetId;
use kiln_store::StoreBuilder;

use crate::clock::Clock;
use crate::source::Prefetcher;
use crate::{IngestCtx, Result, Shard, chunk, map, plan, write};

// Peak bytes a plain shard job holds per uncompressed input byte of its row groups.
const PLAIN_BYTES_PER_INPUT_BYTE: u64 = 3;

pub(crate) fn plain_bytes(plan: &plan::IngestPlan, shard: &plan::PlannedShard) -> u64 {
    let file = &plan.files[shard.file];
    let groups = file.open.row_groups();
    file.row_groups[shard.row_groups.clone()]
        .iter()
        .map(|&rg| groups[rg].total_byte_size().max(0) as u64)
        .sum::<u64>()
        * PLAIN_BYTES_PER_INPUT_BYTE
}

pub(crate) fn map_plain(
    ctx: &IngestCtx,
    plan: &plan::IngestPlan,
    builder: &StoreBuilder,
    clock: &Clock,
    io: &Prefetcher,
    shard: &plan::PlannedShard,
) -> Result<Vec<(DatasetId, String, Shard)>> {
    let file = &plan.files[shard.file];
    let rgs = &file.row_groups[shard.row_groups.clone()];
    let per = map::map_row_groups(ctx, file, rgs, |rg| io.take(shard.file, rg), clock)?;
    clock.write_start.get_or_init(Instant::now);
    file.mains
        .iter()
        .zip(per)
        .map(|(ds, chunks)| {
            let w = write_plain(ctx, builder, clock, ds, &shard.name, &chunks)?;
            Ok((ds.id, shard.name.clone(), w))
        })
        .collect()
}

pub(crate) fn write_plain(
    ctx: &IngestCtx,
    builder: &StoreBuilder,
    clock: &Clock,
    ds: &plan::MappedDataset,
    name: &str,
    chunks: &[chunk::Chunk],
) -> Result<Shard> {
    let kinds: Vec<_> = ds.attrs.iter().map(|a| a.kind).collect();
    let w = clock.write(ds.id, || {
        write::write_shard(
            builder,
            ds.id,
            write::Columns {
                attrs: &kinds,
                tuples: &[],
            },
            name,
            chunks,
            ctx.opts.verify,
            &[],
        )
    })?;
    let mut counts = w.counts;
    chunks.iter().for_each(|c| counts += &c.counts);
    Ok((counts, w.entry, w.check))
}
