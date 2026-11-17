use std::iter::Peekable;

use kiln_core::report::{Counters, Run};
use kiln_geom::PieceSink;
use rayon::prelude::*;

use crate::map::{StoreSorters, class_code, cut_feature, keep_feature, shared_datasets};
use crate::plan::IngestPlan;
use crate::records::JunctionMark;
use crate::runs::{RunReader, next_if};
use crate::{IngestCtx, Pass, Result, WholeFeature, WorkFile};

// Vertices per parallel batch of whole features.
const BATCH_VERTICES: usize = 1 << 22;

// Shared-dataset features one at a time: dp_keep with junction anchors, part keep, cut, interiors.
pub(crate) fn run(ctx: &IngestCtx, run: &mut Run) -> Result<()> {
    let plan = IngestPlan::load(ctx)?;
    let limits = &ctx.settings.limits;
    let mut store = StoreSorters::new(&ctx.work_dir, (ctx.memory_mb << 20) / 2 / 3);
    let mut marks =
        RunReader::<JunctionMark>::open(&ctx.work_file(WorkFile::Junctions))?.peekable();
    for (code, ds) in shared_datasets(&ctx.settings) {
        let mut whole = RunReader::<WholeFeature>::open(&ctx.work_file(WorkFile::Whole(ds)))?;
        let mut row = 0;
        loop {
            let mut batch = Vec::new();
            let mut vertices = 0;
            while vertices < BATCH_VERTICES {
                let Some(wf) = whole.next().transpose()? else {
                    break;
                };
                vertices += wf.parts.iter().map(|p| p.xy.len()).sum::<usize>();
                batch.push((wf, marks_of(&mut marks, code, row)?));
                row += 1;
            }
            if batch.is_empty() {
                break;
            }
            let cuts = batch
                .into_par_iter()
                .map_init(PieceSink::default, |sink, (mut wf, m)| {
                    keep_feature(&mut wf, &m, limits);
                    let class = class_code(&plan, &wf)?;
                    Ok(cut_feature(wf, code, class, limits.max_zoom, sink))
                })
                .collect::<Result<Vec<_>>>()?;
            cuts.into_iter().try_for_each(|c| store.push(c))?;
        }
    }
    let mut counters = Counters::new();
    store.finish(ctx, Pass::Shape, &mut counters)?;
    run.add_counters(&counters);
    Ok(())
}

// The junction marks of one whole-feature row, in (part, index) order.
pub(crate) fn marks_of(
    marks: &mut Peekable<RunReader<JunctionMark>>,
    ds: u8,
    feature: u64,
) -> Result<Vec<JunctionMark>> {
    let mut out = Vec::new();
    while let Some(m) = next_if(marks, |m| (m.ds, m.feature) <= (ds, feature))? {
        if (m.ds, m.feature) == (ds, feature) {
            out.push(m);
        }
    }
    Ok(out)
}
