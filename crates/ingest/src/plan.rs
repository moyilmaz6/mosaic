use std::collections::BTreeSet;

use kiln_core::report::Run;
use kiln_core::{DatasetId, GeomKind, OvertureType};
use parquet::arrow::ProjectionMask;
use rayon::prelude::*;

use crate::attrs::AttrPath;
use crate::source::{OpenFile, SourceFile, list_files};
use crate::{IngestCtx, Result};

// The files and row groups map reads, fixed before map; units are numbered in file order.
pub(crate) struct IngestPlan {
    pub files: Vec<PlannedFile>,
}

pub(crate) struct PlannedFile {
    pub open: OpenFile,
    pub dataset: MappedDataset,
    pub row_groups: Vec<usize>,
    // The unit of row_groups[0]; row group k is unit first_unit + k.
    pub first_unit: u32,
    pub mask: ProjectionMask,
}

// The one dataset a file is mapped for, with its listed attributes.
#[derive(Clone, Debug)]
pub(crate) struct MappedDataset {
    pub id: DatasetId,
    pub code: u8,
    pub attrs: Vec<AttrPath>,
}

const REQUIRED: [&str; 4] = ["id", "geometry", "subtype", "class"];

// Files, footers, row groups by bbox statistics, attribute paths; a type with a dataset not built yet is skipped and noted.
pub(crate) fn build(ctx: &IngestCtx, run: &Run) -> Result<IngestPlan> {
    let types: BTreeSet<OvertureType> = ctx.settings.datasets.keys().map(|ds| ds.ty).collect();
    let mut files = Vec::new();
    for ty in types {
        let datasets: Vec<DatasetId> = ctx
            .settings
            .datasets
            .keys()
            .copied()
            .filter(|ds| ds.ty == ty)
            .collect();
        let built = |ds: &DatasetId| {
            ds.kind == GeomKind::Polygon && !ctx.settings.limits.shared_stretches.contains(ds)
        };
        if !datasets.iter().all(built) {
            for ds in &datasets {
                run.add_note(format!("{ds}: not built yet"));
            }
            continue;
        }
        let [id] = datasets[..] else {
            unreachable!("a type has one polygon dataset")
        };
        let specs = &ctx.settings.datasets[&id].attributes;
        let dataset = MappedDataset {
            id,
            code: ctx
                .settings
                .dataset_code(id)
                .expect("an enabled dataset has a code"),
            attrs: specs
                .iter()
                .map(|a| AttrPath::new(&a.path, a.kind))
                .collect(),
        };
        let paths: Vec<&str> = REQUIRED
            .into_iter()
            .chain(specs.iter().map(|a| a.path.as_str()))
            .collect();
        let planned = list_files(&ctx.opts.source, ty, ctx.opts.bbox)?
            .into_par_iter()
            .map(|file| plan_file(ctx, file, &dataset, &paths))
            .collect::<Result<Vec<_>>>()?;
        let mut present = vec![false; dataset.attrs.len()];
        for (file, found) in planned {
            present.iter_mut().zip(found).for_each(|(p, f)| *p |= f);
            if !file.row_groups.is_empty() {
                files.push(file);
            }
        }
        for (spec, _) in specs.iter().zip(present).filter(|(_, p)| !p) {
            run.add_note(format!("{id}: no source column for {}", spec.path));
        }
    }
    let mut unit = 0u32;
    for file in &mut files {
        file.first_unit = unit;
        unit += file.row_groups.len() as u32;
    }
    Ok(IngestPlan { files })
}

fn plan_file(
    ctx: &IngestCtx,
    file: SourceFile,
    dataset: &MappedDataset,
    paths: &[&str],
) -> Result<(PlannedFile, Vec<bool>)> {
    let open = OpenFile::open(file)?;
    let row_groups = (0..open.row_groups().len())
        .filter(|&rg| ctx.opts.bbox.is_none_or(|b| open.overlaps(rg, &b)))
        .collect();
    let (mask, mut found) = open.mask(paths.iter().copied());
    let attrs = found.split_off(REQUIRED.len());
    Ok((
        PlannedFile {
            open,
            dataset: dataset.clone(),
            row_groups,
            first_unit: 0,
            mask,
        },
        attrs,
    ))
}
