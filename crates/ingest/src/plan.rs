use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use kiln_core::report::Run;
use kiln_core::{ClassCode, ClassKey, DatasetId, OvertureType};
use rayon::prelude::*;
use serde_json::{Value, json};

use crate::runs::io_error;
use crate::source::{Location, OpenFile, SourceFile, list_files, str_at};
use crate::{IngestCtx, IngestError, Result, Source, WorkFile};

// Files, row groups and columns to read, and the class dictionary of every dataset, fixed before map.
pub(crate) struct IngestPlan {
    classes: BTreeMap<DatasetId, Vec<ClassKey>>,
    absent: BTreeMap<DatasetId, Vec<String>>,
    release: String,
    files: Vec<PlannedFile>,
}

pub(crate) struct PlannedFile {
    pub file: SourceFile,
    pub row_groups: Vec<usize>,
}

impl IngestPlan {
    // Reads the plan written by `run`.
    pub fn load(ctx: &IngestCtx) -> Result<IngestPlan> {
        let path = ctx.work_file(WorkFile::Plan);
        let text = fs::read(&path).map_err(io_error(&path))?;
        let v: Value = serde_json::from_slice(&text).map_err(|e| bad(&path, e))?;
        let files = list(&v, "files", &path)?
            .iter()
            .map(|f| {
                let ty = str_field(f, "type", &path)?;
                let ty = OvertureType::ALL
                    .into_iter()
                    .find(|t| t.name() == ty)
                    .ok_or_else(|| bad(&path, format!("unknown type {ty}")))?;
                let name = str_field(f, "path", &path)?.to_owned();
                let location = match f.get("remote").and_then(Value::as_bool) {
                    Some(true) => Location::Remote(name),
                    _ => Location::Local(PathBuf::from(name)),
                };
                let row_groups = list(f, "row_groups", &path)?
                    .iter()
                    .map(|g| g.as_u64().map(|g| g as usize))
                    .collect::<Option<_>>()
                    .ok_or_else(|| bad(&path, "row group"))?;
                Ok(PlannedFile {
                    file: SourceFile {
                        ty,
                        location,
                        bytes: f.get("bytes").and_then(Value::as_u64).unwrap_or(0),
                        etag: f.get("etag").and_then(Value::as_str).map(str::to_owned),
                        bbox: None,
                    },
                    row_groups,
                })
            })
            .collect::<Result<_>>()?;
        let mut classes = BTreeMap::new();
        let mut absent = BTreeMap::new();
        for (name, d) in v
            .get("datasets")
            .and_then(Value::as_object)
            .ok_or_else(|| bad(&path, "datasets"))?
        {
            let ds: DatasetId = name.parse().map_err(|e| bad(&path, e))?;
            let keys = list(d, "classes", &path)?
                .iter()
                .map(|k| {
                    let part = |i: usize| k.get(i).and_then(Value::as_str).map(str::to_owned);
                    ClassKey {
                        subtype: part(0),
                        class: part(1),
                    }
                })
                .collect();
            let paths = list(d, "absent", &path)?
                .iter()
                .filter_map(|p| p.as_str().map(str::to_owned))
                .collect();
            classes.insert(ds, keys);
            absent.insert(ds, paths);
        }
        Ok(IngestPlan {
            classes,
            absent,
            release: str_field(&v, "release", &path)?.to_owned(),
            files,
        })
    }

    // The plan of the enabled datasets (of one type only when `only` is given).
    pub fn build(ctx: &IngestCtx, only: Option<OvertureType>) -> Result<IngestPlan> {
        let types: BTreeSet<OvertureType> = ctx
            .settings
            .datasets
            .keys()
            .map(|ds| ds.ty)
            .filter(|ty| only.is_none_or(|o| o == *ty))
            .collect();
        let mut plan = IngestPlan {
            classes: BTreeMap::new(),
            absent: BTreeMap::new(),
            release: release(&ctx.opts.source),
            files: Vec::new(),
        };
        for ty in types {
            let datasets: Vec<DatasetId> = ctx
                .settings
                .datasets
                .keys()
                .copied()
                .filter(|ds| ds.ty == ty)
                .collect();
            let paths: BTreeSet<&str> = datasets
                .iter()
                .flat_map(|ds| {
                    let s = &ctx.settings.datasets[ds];
                    s.attributes.iter().chain(&s.range_attributes)
                })
                .map(|a| a.path.as_str())
                .collect();
            let scans = list_files(&ctx.opts.source, ty, ctx.opts.bbox)?
                .into_par_iter()
                .map(|file| scan(file, ctx, &paths))
                .collect::<Result<Vec<_>>>()?;
            let mut keys = BTreeSet::new();
            let mut present = BTreeSet::new();
            for scan in scans {
                keys.extend(scan.classes);
                present.extend(scan.present);
                if !scan.file.row_groups.is_empty() {
                    plan.files.push(scan.file);
                }
            }
            for ds in datasets {
                let s = &ctx.settings.datasets[&ds];
                let missing = s
                    .attributes
                    .iter()
                    .chain(&s.range_attributes)
                    .map(|a| a.path.clone())
                    .filter(|p| !present.contains(p.as_str()))
                    .collect();
                plan.classes.insert(ds, keys.iter().cloned().collect());
                plan.absent.insert(ds, missing);
            }
        }
        Ok(plan)
    }

    fn save(&self, ctx: &IngestCtx) -> Result<()> {
        let files: Vec<Value> = self
            .files
            .iter()
            .map(|f| {
                json!({
                    "type": f.file.ty.name(),
                    "path": f.file.location.name(),
                    "remote": matches!(f.file.location, Location::Remote(_)),
                    "bytes": f.file.bytes,
                    "etag": f.file.etag,
                    "row_groups": f.row_groups,
                })
            })
            .collect();
        let datasets: serde_json::Map<String, Value> = self
            .classes
            .iter()
            .map(|(ds, keys)| {
                let keys: Vec<Value> = keys.iter().map(|k| json!([k.subtype, k.class])).collect();
                (
                    ds.to_string(),
                    json!({ "classes": keys, "absent": self.absent(*ds) }),
                )
            })
            .collect();
        let v = json!({ "release": self.release, "files": files, "datasets": datasets });
        let path = ctx.work_file(WorkFile::Plan);
        fs::create_dir_all(&ctx.work_dir).map_err(io_error(&ctx.work_dir))?;
        let temp = ctx.work_dir.join("plan.tmp");
        fs::write(&temp, v.to_string()).map_err(io_error(&temp))?;
        fs::rename(&temp, &path).map_err(io_error(&path))
    }

    // Sorted; a ClassCode indexes this list, as in the manifest.
    pub fn classes(&self, ds: DatasetId) -> &[ClassKey] {
        self.classes.get(&ds).map_or(&[], Vec::as_slice)
    }

    pub fn class_code(&self, ds: DatasetId, key: &ClassKey) -> Option<ClassCode> {
        let i = self.classes(ds).binary_search(key).ok()?;
        u16::try_from(i).ok().map(ClassCode)
    }

    // Listed attribute paths that no source file of the dataset's type has.
    pub fn absent(&self, ds: DatasetId) -> &[String] {
        self.absent.get(&ds).map_or(&[], Vec::as_slice)
    }

    pub fn release(&self) -> &str {
        &self.release
    }

    pub fn files(&self) -> &[PlannedFile] {
        &self.files
    }
}

// Files, row groups, columns, work sizes and class dictionaries. A bbox ingest treats the extract as its world.
pub(crate) fn run(ctx: &IngestCtx, _run: &mut Run) -> Result<()> {
    IngestPlan::build(ctx, None)?.save(ctx)
}

struct Scan<'a> {
    file: PlannedFile,
    classes: BTreeSet<ClassKey>,
    present: Vec<&'a str>,
}

// Row groups that may hold features in the bbox, the class keys they carry, and which paths exist.
fn scan<'a>(file: SourceFile, ctx: &IngestCtx, paths: &BTreeSet<&'a str>) -> Result<Scan<'a>> {
    let open = OpenFile::open(&file)?;
    let row_groups: Vec<usize> = (0..open.row_groups())
        .filter(|&rg| ctx.opts.bbox.is_none_or(|b| open.overlaps(rg, &b)))
        .collect();
    let mut classes = BTreeSet::new();
    for &rg in &row_groups {
        for batch in open.read(rg, &["subtype", "class"])? {
            let batch = batch?;
            let subtype = batch.column_by_name("subtype");
            let class = batch.column_by_name("class");
            let mut seen = HashSet::new();
            for row in 0..batch.num_rows() {
                seen.insert((
                    subtype.and_then(|c| str_at(c, row)),
                    class.and_then(|c| str_at(c, row)),
                ));
            }
            classes.extend(seen.into_iter().map(|(s, c)| ClassKey {
                subtype: s.map(str::to_owned),
                class: c.map(str::to_owned),
            }));
        }
    }
    Ok(Scan {
        present: paths.iter().copied().filter(|p| open.has_path(p)).collect(),
        file: PlannedFile { file, row_groups },
        classes,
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
    let parts: Vec<&str> = date.split('-').collect();
    digits(patch) && parts.len() == 3 && parts.iter().all(|p| digits(p))
}

fn bad(path: &Path, message: impl std::fmt::Display) -> IngestError {
    IngestError::Source(format!("{}: bad plan: {message}", path.display()))
}

fn list<'a>(v: &'a Value, key: &str, path: &Path) -> Result<&'a Vec<Value>> {
    v.get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| bad(path, key))
}

fn str_field<'a>(v: &'a Value, key: &str, path: &Path) -> Result<&'a str> {
    v.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| bad(path, key))
}
