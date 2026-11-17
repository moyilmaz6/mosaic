use std::path::Path;

use kiln_core::report::{Counters, Run};
use kiln_core::{DatasetId, GersId};

use crate::map::{bump, shared_datasets};
use crate::records::{JunctionMark, SegmentRec};
use crate::runs::{Record, RunReader, RunWriter, Sorter, next_if, take};
use crate::{IngestCtx, IngestError, Result, WorkFile};

// Partners and junctions of shared-dataset rings from the sorted segments.
pub(crate) fn run(ctx: &IngestCtx, run: &mut Run) -> Result<()> {
    let datasets = shared_datasets(&ctx.settings);
    let counters = junctions(&ctx.work_dir, &datasets, (ctx.memory_mb << 20) / 2)?;
    run.add_counters(&counters);
    Ok(())
}

// The vertex count of one shared-dataset ring; written by map in row order, one file per dataset.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct RingRec {
    pub ds: u8,
    pub feature: u64,
    pub part: u32,
    pub n: u32,
}

pub(crate) fn rings_file(ds: DatasetId) -> String {
    format!("rings.{ds}.run")
}

// The partner set (hash of the other features' ids) of one segment that has partners.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct PartnerRec {
    ds: u8,
    feature: u64,
    part: u32,
    index: u32,
    partners: u128,
}

// Reads `segments.run` and the ring files of `datasets` in `dir`; writes `junctions.run` there.
pub(crate) fn junctions(dir: &Path, datasets: &[(u8, DatasetId)], budget: u64) -> Result<Counters> {
    let mut counters = Counters::new();
    let mut sorter = Sorter::<PartnerRec>::new(dir, budget);
    let mut group: Vec<SegmentRec> = Vec::new();
    for seg in RunReader::<SegmentRec>::open(&dir.join(WorkFile::Segments.name()))? {
        let seg = seg?;
        if group
            .last()
            .is_some_and(|g| (g.ds, g.a, g.b) != (seg.ds, seg.a, seg.b))
        {
            bump(
                &mut counters,
                "segments.shared",
                partners(&group, &mut sorter)?,
            );
            group.clear();
        }
        group.push(seg);
    }
    bump(
        &mut counters,
        "segments.shared",
        partners(&group, &mut sorter)?,
    );
    let partners_path = dir.join("partners.run");
    sorter.finish(&partners_path)?;

    let mut partners = RunReader::<PartnerRec>::open(&partners_path)?.peekable();
    let mut marks = RunWriter::<JunctionMark>::create(&dir.join(WorkFile::Junctions.name()))?;
    let mut sets: Vec<Option<u128>> = Vec::new();
    for &(code, ds) in datasets {
        for ring in RunReader::<RingRec>::open(&dir.join(rings_file(ds)))? {
            let ring = ring?;
            let key = (code, ring.feature, ring.part);
            sets.clear();
            sets.resize(ring.n as usize, None);
            let mut any = false;
            while let Some(p) = next_if(&mut partners, |p| (p.ds, p.feature, p.part) <= key)? {
                let slot = sets
                    .get_mut(p.index as usize)
                    .filter(|_| (p.ds, p.feature, p.part) == key)
                    .ok_or_else(|| {
                        IngestError::Source(format!("{ds}: segment without its ring"))
                    })?;
                *slot = Some(p.partners);
                any = true;
            }
            if !any {
                continue;
            }
            let n = sets.len();
            for v in 0..n {
                if sets[(v + n - 1) % n] != sets[v] {
                    bump(&mut counters, "junctions", 1);
                    marks.push(&JunctionMark {
                        ds: code,
                        feature: ring.feature,
                        part: ring.part,
                        index: v as u32,
                    })?;
                }
            }
        }
    }
    if partners.next().is_some() {
        return Err(IngestError::Source(
            "segments without their rings".to_owned(),
        ));
    }
    marks.finish()?;
    Ok(counters)
}

// One group of equal segments: each member's partners are the other ids in the group.
fn partners(group: &[SegmentRec], out: &mut Sorter<PartnerRec>) -> Result<u64> {
    let mut ids: Vec<GersId> = group.iter().map(|s| s.id).collect();
    ids.sort_unstable();
    ids.dedup();
    if ids.len() < 2 {
        return Ok(0);
    }
    for s in group {
        let mut h = blake3::Hasher::new();
        for id in ids.iter().filter(|id| **id != s.id) {
            h.update(&id.0.to_le_bytes());
        }
        let mut first = [0; 16];
        first.copy_from_slice(&h.finalize().as_bytes()[..16]);
        out.push(PartnerRec {
            ds: s.ds,
            feature: s.feature,
            part: s.part,
            index: s.index,
            partners: u128::from_le_bytes(first),
        })?;
    }
    Ok(group.len() as u64)
}

impl Record for RingRec {
    fn encode(&self, out: &mut Vec<u8>) {
        out.push(self.ds);
        out.extend_from_slice(&self.feature.to_le_bytes());
        out.extend_from_slice(&self.part.to_le_bytes());
        out.extend_from_slice(&self.n.to_le_bytes());
    }

    fn decode(input: &mut &[u8]) -> std::io::Result<Self> {
        Ok(RingRec {
            ds: take::<1>(input)?[0],
            feature: u64::from_le_bytes(take(input)?),
            part: u32::from_le_bytes(take(input)?),
            n: u32::from_le_bytes(take(input)?),
        })
    }
}

impl Record for PartnerRec {
    fn encode(&self, out: &mut Vec<u8>) {
        out.push(self.ds);
        out.extend_from_slice(&self.feature.to_le_bytes());
        out.extend_from_slice(&self.part.to_le_bytes());
        out.extend_from_slice(&self.index.to_le_bytes());
        out.extend_from_slice(&self.partners.to_le_bytes());
    }

    fn decode(input: &mut &[u8]) -> std::io::Result<Self> {
        Ok(PartnerRec {
            ds: take::<1>(input)?[0],
            feature: u64::from_le_bytes(take(input)?),
            part: u32::from_le_bytes(take(input)?),
            index: u32::from_le_bytes(take(input)?),
            partners: u128::from_le_bytes(take(input)?),
        })
    }
}
