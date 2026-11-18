use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use kiln_core::report::Run;
use kiln_core::{DatasetId, GeomKind, OvertureType};
use kiln_settings::AttrKind;
use parquet::arrow::ProjectionMask;
use rayon::prelude::*;

use crate::attrs::AttrPath;
use crate::source::{OpenFile, SourceFile, list_files};
use crate::{IngestCtx, Result, Source};

// The files and row groups map reads and the shards they make, fixed before map.
pub(crate) struct IngestPlan {
    pub release: String,
    pub files: Vec<PlannedFile>,
    pub shards: Vec<PlannedShard>,
    // Per dataset, the listed attribute paths no file has.
    pub absent: BTreeMap<DatasetId, Vec<String>>,
}

pub(crate) struct PlannedFile {
    pub open: OpenFile,
    pub dataset: MappedDataset,
    pub row_groups: Vec<usize>,
    pub mask: ProjectionMask,
}

// A run of consecutive row groups of one file, cut where its compressed bytes reach `shard_bytes`.
pub(crate) struct PlannedShard {
    pub file: usize,
    // Indexes of `PlannedFile::row_groups`.
    pub row_groups: Range<usize>,
    // `<file ordinal>-<first row group>`: a function of the source only.
    pub name: String,
}

// The one dataset a file is mapped for, with its listed attributes.
#[derive(Clone, Debug)]
pub(crate) struct MappedDataset {
    pub id: DatasetId,
    pub attrs: Vec<AttrPath>,
    // Read as a string dictionary in place of the `class` column.
    pub class_from: Option<AttrPath>,
}

const REQUIRED: [&str; 4] = ["id", "geometry", "subtype", "class"];

// Files, footers, row groups by bbox statistics, attribute paths; a type with a dataset not built yet is skipped and noted.
pub(crate) fn build(ctx: &IngestCtx, run: &Run) -> Result<IngestPlan> {
    let types: BTreeSet<OvertureType> = ctx.settings.datasets.keys().map(|ds| ds.ty).collect();
    let mut files = Vec::new();
    let mut absent = BTreeMap::new();
    for ty in types {
        let datasets: Vec<DatasetId> = ctx
            .settings
            .datasets
            .keys()
            .copied()
            .filter(|ds| ds.ty == ty)
            .collect();
        let built = |ds: &DatasetId| match ds.kind {
            GeomKind::Point => true,
            GeomKind::Polygon => !ctx.settings.limits.shared_stretches.contains(ds),
            GeomKind::Line => false,
        };
        if !datasets.iter().all(built) {
            for ds in &datasets {
                run.add_note(format!("{ds}: not built yet"));
            }
            continue;
        }
        let [id] = datasets[..] else {
            unreachable!("a type has one point or polygon dataset")
        };
        let settings = &ctx.settings.datasets[&id];
        let specs = &settings.attributes;
        let class_from = settings.class_from.as_deref();
        let dataset = MappedDataset {
            id,
            attrs: specs
                .iter()
                .map(|a| AttrPath::new(&a.path, a.kind))
                .collect(),
            class_from: class_from.map(|p| AttrPath::new(p, AttrKind::String)),
        };
        let paths: Vec<&str> = REQUIRED
            .into_iter()
            .chain(specs.iter().map(|a| a.path.as_str()))
            .chain(class_from)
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
        let missing: Vec<String> = specs
            .iter()
            .zip(present)
            .filter(|(_, p)| !p)
            .map(|(spec, _)| spec.path.clone())
            .collect();
        for path in &missing {
            run.add_note(format!("{id}: no source column for {path}"));
        }
        absent.insert(id, missing);
    }
    let shard_bytes = ctx.settings.store.shard_bytes;
    let mut shards = Vec::new();
    for (f, file) in files.iter().enumerate() {
        let groups = file.open.row_groups();
        let mut start = 0;
        let mut bytes = 0u64;
        for (k, &rg) in file.row_groups.iter().enumerate() {
            bytes += groups[rg].compressed_size().max(0) as u64;
            if bytes >= shard_bytes || k + 1 == file.row_groups.len() {
                shards.push(PlannedShard {
                    file: f,
                    row_groups: start..k + 1,
                    name: format!("{f:04}-{:04}", file.row_groups[start]),
                });
                (start, bytes) = (k + 1, 0);
            }
        }
    }
    Ok(IngestPlan {
        release: release(&ctx.opts.source),
        files,
        shards,
        absent,
    })
}

// The release id: the last URL segment, or the nearest directory named like `2026-10-21.0`.
fn release(source: &Source) -> String {
    let id = match source {
        Source::Url(url) => url.rsplit('/').next(),
        Source::Dir(dir) => dir
            .ancestors()
            .filter_map(|a| a.file_name()?.to_str())
            .find(|name| is_release(name)),
    };
    id.unwrap_or_default().to_owned()
}

fn is_release(name: &str) -> bool {
    let Some((date, patch)) = name.split_once('.') else {
        return false;
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    digits(patch) && date.split('-').count() == 3 && date.split('-').all(digits)
}

fn plan_file(
    ctx: &IngestCtx,
    file: SourceFile,
    dataset: &MappedDataset,
    paths: &[&str],
) -> Result<(PlannedFile, Vec<bool>)> {
    let open = OpenFile::open(file, dataset.class_from.as_ref())?;
    let row_groups = (0..open.row_groups().len())
        .filter(|&rg| ctx.opts.bbox.is_none_or(|b| open.overlaps(rg, &b)))
        .collect();
    let (mask, mut found) = open.mask(paths.iter().copied());
    let mut attrs = found.split_off(REQUIRED.len());
    attrs.truncate(dataset.attrs.len());
    Ok((
        PlannedFile {
            open,
            dataset: dataset.clone(),
            row_groups,
            mask,
        },
        attrs,
    ))
}
