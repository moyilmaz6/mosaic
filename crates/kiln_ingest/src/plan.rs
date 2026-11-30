use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use kiln_core::report::Run;
use kiln_core::{DataType, DatasetId, GeomKind, Simplify};
use kiln_settings::{AttrKind, CentreSettings};
use parquet::arrow::ProjectionMask;
use rayon::prelude::*;

use crate::attrs::AttrPath;
use crate::country::Need;
use crate::filter::{self, ClassFilter};
use crate::natural_earth::place_column;
use crate::source::{OpenFile, SourceFile, list_files};
use crate::{IngestCtx, IngestError, Result, Source};

// The files and row groups map reads and the shards they make, fixed before map.
pub(crate) struct IngestPlan {
    pub release: String,
    pub files: Vec<PlannedFile>,
    pub shards: Vec<PlannedShard>,
    // Per dataset, the listed attribute paths no file has.
    pub absent: BTreeMap<DatasetId, Vec<String>>,
    // Per type, the columns read as the subtype and the class.
    pub keys: BTreeMap<DataType, [&'static str; 2]>,
    pub countries: Need,
    // The land cover dataset when the settings hold it; written from its own files, not from the source.
    pub landcover: Option<MappedDataset>,
    // Natural Earth's datasets when the settings hold any; from its own files.
    pub natural_earth: Option<NaturalEarthPlan>,
}

// Natural Earth's polygon, label and line datasets, each when written, at least one.
pub(crate) struct NaturalEarthPlan {
    pub polygon: Option<MappedDataset>,
    pub label: Option<MappedDataset>,
    pub line: Option<LineDataset>,
}

// A file is read once for every dataset of its type; map routes each row to the dataset of its geometry kind.
pub(crate) struct PlannedFile {
    pub open: OpenFile,
    // The point and polygon datasets, polygon first, then the polygon's label dataset.
    pub mains: Vec<MappedDataset>,
    pub line: Option<LineDataset>,
    pub row_groups: Vec<usize>,
    pub mask: ProjectionMask,
}

impl PlannedFile {
    // The dataset that takes the file's map time and the rows no dataset maps: the first main, else the line.
    pub fn lead(&self) -> DatasetId {
        self.mains
            .first()
            .or(self.line.as_ref().map(|l| &l.ds))
            .expect("a planned file maps at least one dataset")
            .id
    }
}

// A run of consecutive row groups of one file, cut where its compressed bytes reach `shard_bytes`.
pub(crate) struct PlannedShard {
    pub file: usize,
    // Indexes of `PlannedFile::row_groups`.
    pub row_groups: Range<usize>,
    // `<file ordinal>-<first row group>`: a function of the source only.
    pub name: String,
}

#[derive(Clone, Debug)]
pub(crate) struct MappedDataset {
    pub id: DatasetId,
    pub attrs: Vec<AttrPath>,
    // The subtype and class columns, read as string dictionaries.
    pub key: [AttrPath; 2],
    pub filter: Option<ClassFilter>,
    pub simplify: Simplify,
}

// A line dataset: `ds.attrs` are its `attributes`, `ranged` its `range_attributes`; tuple fields are both in turn,
// then with centre lines the split zoom.
#[derive(Clone, Debug)]
pub(crate) struct LineDataset {
    pub ds: MappedDataset,
    pub ranged: Vec<AttrPath>,
    pub centre: Option<CentrePlan>,
}

// The centre line dataset of a line dataset, its settings, and the columns its matching reads per row:
// see `kiln_overture::Divided`.
#[derive(Clone, Debug)]
pub(crate) struct CentrePlan {
    pub id: DatasetId,
    pub settings: CentreSettings,
    pub rules: AttrPath,
    pub name: AttrPath,
    pub routes: AttrPath,
    pub link: (AttrPath, &'static str),
    pub link_rules: AttrPath,
    pub link_flag: (AttrPath, &'static str),
}

impl LineDataset {
    pub fn fields(&self) -> Vec<AttrKind> {
        let split = self.centre.as_ref().map(|_| AttrKind::Int);
        self.ds
            .attrs
            .iter()
            .chain(&self.ranged)
            .map(|a| a.kind)
            .chain(split)
            .collect()
    }
}

const REQUIRED: [&str; 2] = ["id", "geometry"];
const HIERARCHY: [&str; 4] = [
    "hierarchies.division_id",
    "hierarchies.subtype",
    "hierarchies.name",
    "country",
];
// What the Natural Earth join reads of a division row.
const NE_JOIN: [&str; 2] = ["subtype", "wikidata"];

// Files, footers, row groups by bbox statistics, attribute paths; every enabled dataset of a type reads its files.
pub(crate) fn build(ctx: &IngestCtx, run: &Run) -> Result<IngestPlan> {
    let types: BTreeSet<DataType> = ctx.opts.settings.datasets.keys().map(|ds| ds.ty).collect();
    let mut files = Vec::new();
    let mut absent = BTreeMap::new();
    let mut keys = BTreeMap::new();
    let mut landcover = None;
    let mut natural_earth = None;
    for ty in types {
        let datasets: Vec<DatasetId> = ctx
            .opts
            .settings
            .datasets
            .keys()
            .copied()
            .filter(|ds| ds.ty == ty)
            .collect();
        let mapped = |id: DatasetId| -> Result<MappedDataset> {
            let settings = &ctx.opts.settings.datasets[&id];
            let schema = filter::keyed(id, settings).map_err(IngestError::Data)?;
            let ancestors = settings.ancestors.iter().map(|name| AttrPath {
                root: name.clone(),
                tail: Vec::new(),
                kind: AttrKind::String,
                ancestor: kiln_overture::ANCESTORS
                    .iter()
                    .position(|a| a == name)
                    .map(|i| i as u8),
                ne_place: None,
            });
            let places = settings.natural_earth.iter().filter_map(|name| {
                let (i, kind) = place_column(name)?;
                Some(AttrPath {
                    ne_place: Some(i),
                    ..AttrPath::new(name, kind)
                })
            });
            Ok(MappedDataset {
                id,
                attrs: settings
                    .attributes
                    .iter()
                    .map(|a| AttrPath::new(&a.path, a.kind))
                    .chain(ancestors)
                    .chain(places)
                    .collect(),
                key: schema.key().map(|p| AttrPath::new(p, AttrKind::String)),
                filter: settings
                    .filter
                    .as_deref()
                    .map(|s| ClassFilter::compile(schema, s))
                    .transpose()
                    .map_err(|e| IngestError::Data(format!("dataset.\"{id}\".where: {e}")))?,
                simplify: settings.simplify,
            })
        };
        // Point sorts before polygon, so reversed the polygon comes first; label datasets follow.
        let mut mains: Vec<MappedDataset> = datasets
            .iter()
            .rev()
            .filter(|ds| ds.kind != GeomKind::Line)
            .map(|&id| mapped(id))
            .collect::<Result<_>>()?;
        let labels: Vec<MappedDataset> = mains
            .iter()
            .filter(|ds| ctx.opts.settings.datasets[&ds.id].label)
            .filter_map(|ds| {
                Some(MappedDataset {
                    id: ds.id.label()?,
                    ..ds.clone()
                })
            })
            .collect();
        mains.extend(labels);
        let line = datasets
            .iter()
            .find(|ds| ds.kind == GeomKind::Line)
            .map(|&id| -> Result<LineDataset> {
                let settings = &ctx.opts.settings.datasets[&id];
                let centre = settings.centre.as_ref().and_then(|centre| {
                    let divided = kiln_overture::of(ty).divided?;
                    let (link, value) = divided.link;
                    let (flags, flag) = divided.link_flag;
                    Some(CentrePlan {
                        id: id.centre()?,
                        settings: centre.clone(),
                        rules: AttrPath::new(divided.rules, AttrKind::String),
                        name: AttrPath::new(divided.name, AttrKind::String),
                        routes: AttrPath::new(divided.routes, AttrKind::String),
                        link: (AttrPath::new(link, AttrKind::String), value),
                        link_rules: AttrPath::new(divided.link_rules, AttrKind::String),
                        link_flag: (AttrPath::new(flags, AttrKind::String), flag),
                    })
                });
                Ok(LineDataset {
                    ds: mapped(id)?,
                    ranged: settings
                        .range_attributes
                        .iter()
                        .map(|a| AttrPath::new(&a.path, a.kind))
                        .collect(),
                    centre,
                })
            })
            .transpose()?;
        let centre = line.as_ref().and_then(|l| l.centre.as_ref());
        // Listed paths per dataset: a point or polygon dataset's attributes, a line dataset's tuple fields.
        let lists: Vec<(DatasetId, Vec<&str>)> = datasets
            .iter()
            .map(|&id| {
                let s = &ctx.opts.settings.datasets[&id];
                let ranged = s
                    .range_attributes
                    .iter()
                    .filter(|_| id.kind == GeomKind::Line);
                let paths = s
                    .attributes
                    .iter()
                    .chain(ranged)
                    .map(|a| a.path.as_str())
                    .collect();
                (id, paths)
            })
            .collect();
        // The datasets of a type share their key.
        let key = filter::keyed(datasets[0], &ctx.opts.settings.datasets[&datasets[0]])
            .map_err(IngestError::Data)?
            .key();
        keys.insert(ty, key);
        if !ty.is_overture() {
            let mut mains = mains.into_iter();
            match ty {
                DataType::NaturalEarth => {
                    let settings = &ctx.opts.settings.datasets;
                    let polygon = mains.next().filter(|p| !settings[&p.id].label_only);
                    let label = mains.next();
                    let ids = polygon
                        .iter()
                        .chain(&label)
                        .chain(line.as_ref().map(|l| &l.ds));
                    absent.extend(ids.map(|ds| (ds.id, Vec::new())));
                    natural_earth = (polygon.is_some() || label.is_some() || line.is_some())
                        .then_some(NaturalEarthPlan {
                            polygon,
                            label,
                            line,
                        });
                }
                _ => {
                    landcover = mains.next();
                    absent.extend(landcover.iter().map(|ds| (ds.id, Vec::new())));
                }
            }
            continue;
        }
        let key_paths = key.map(|p| AttrPath::new(p, AttrKind::String));
        let matched = centre.map(|c| {
            [
                &c.rules,
                &c.name,
                &c.routes,
                &c.link.0,
                &c.link_rules,
                &c.link_flag.0,
            ]
            .map(AttrPath::dotted)
        });
        let hierarchies = ty == DataType::Division
            && datasets
                .iter()
                .any(|id| !ctx.opts.settings.datasets[id].ancestors.is_empty());
        let places = datasets
            .iter()
            .any(|id| !ctx.opts.settings.datasets[id].natural_earth.is_empty());
        let paths: Vec<&str> = REQUIRED
            .into_iter()
            .chain(lists.iter().flat_map(|(_, p)| p.iter().copied()))
            .chain(key)
            .chain(matched.iter().flatten().map(String::as_str))
            .chain(HIERARCHY.into_iter().filter(|_| hierarchies))
            .chain(NE_JOIN.into_iter().filter(|_| places))
            .collect();
        let planned = list_files(&ctx.remote, &ctx.opts.source, ty, ctx.opts.bbox)?
            .into_par_iter()
            .map(|file| plan_file(ctx, file, &mains, &line, &key_paths, &paths))
            .collect::<Result<Vec<_>>>()?;
        let listed: usize = lists.iter().map(|(_, p)| p.len()).sum();
        let mut present = vec![false; listed];
        for (file, found) in planned {
            present.iter_mut().zip(found).for_each(|(p, f)| *p |= f);
            if !file.row_groups.is_empty() {
                files.push(file);
            }
        }
        let mut present = present.into_iter();
        for (id, paths) in lists {
            let missing: Vec<String> = paths
                .iter()
                .zip(present.by_ref())
                .filter(|(_, p)| !p)
                .map(|(path, _)| (*path).to_owned())
                .collect();
            for path in &missing {
                run.add_note(format!("{id}: no source column for {path}"));
            }
            if let Some(label) = id.label().filter(|_| ctx.opts.settings.datasets[&id].label) {
                absent.insert(label, missing.clone());
            }
            if let Some(c) = centre.filter(|c| c.id.source() == id) {
                absent.insert(c.id, missing.clone());
            }
            absent.insert(id, missing);
        }
    }
    let shard_bytes = ctx.opts.settings.store.shard_bytes;
    let mut shards = Vec::new();
    for (f, file) in files
        .iter()
        .enumerate()
        .filter(|(_, f)| !f.mains.is_empty())
    {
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
    let listing = ctx
        .opts
        .settings
        .datasets
        .iter()
        .filter(|(_, ds)| !ds.ancestors.is_empty());
    let countries = listing.fold(Need::None, |need, (id, _)| match id.ty {
        DataType::Division => need.max(Need::Codes),
        _ => Need::Areas,
    });
    Ok(IngestPlan {
        release: release(&ctx.opts.source),
        files,
        shards,
        absent,
        keys,
        countries,
        landcover,
        natural_earth,
    })
}

// The release id: the last URL segment, or the nearest directory named like `2026-10-21.0`.
pub(crate) fn release(source: &Source) -> String {
    let id = match source {
        Source::Url(url) => url.rsplit('/').next(),
        Source::Dir(dir) => dir
            .ancestors()
            .filter_map(|a| a.file_name()?.to_str())
            .find(|name| is_release(name)),
    };
    id.unwrap_or_default().to_owned()
}

pub(crate) fn is_release(name: &str) -> bool {
    let Some((date, patch)) = name.split_once('.') else {
        return false;
    };
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    digits(patch) && date.split('-').count() == 3 && date.split('-').all(digits)
}

// Returns the file and, per listed path after REQUIRED, whether the file has it.
fn plan_file(
    ctx: &IngestCtx,
    file: SourceFile,
    mains: &[MappedDataset],
    line: &Option<LineDataset>,
    key: &[AttrPath],
    paths: &[&str],
) -> Result<(PlannedFile, Vec<bool>)> {
    let open = OpenFile::open(file, key, &ctx.remote)?;
    let row_groups = (0..open.row_groups().len())
        .filter(|&rg| ctx.opts.bbox.is_none_or(|b| open.overlaps(rg, &b)))
        .collect();
    let (mask, mut found) = open.mask(paths.iter().copied());
    let attrs = found.split_off(REQUIRED.len());
    Ok((
        PlannedFile {
            open,
            mains: mains.to_vec(),
            line: line.clone(),
            row_groups,
            mask,
        },
        attrs,
    ))
}
