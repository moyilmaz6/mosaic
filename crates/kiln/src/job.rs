use std::collections::BTreeSet;
use std::fmt::Display;
use std::path::{Component, Path, PathBuf};
use std::str::FromStr;

use kiln_core::{Bbox, MAX_LAT, Resources, WorldXY, ZoomRange, project, unproject};
use kiln_profile::{Profile, ProfileSource};
use serde::{Deserialize, Deserializer};

use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    // Baked one after another into one archive; a file without [[part]] is one part.
    pub parts: Vec<JobPart>,
    pub bake: JobBake,
    pub resources: Resources,
}

#[derive(Clone, Debug, PartialEq)]
pub struct JobPart {
    // In a file: a name under `<kiln home>/stores`, an absolute path, or left out for the file's stem.
    pub store: PathBuf,
    // None = bake the existing store as it is, with no ingest and no fingerprint check.
    pub ingest: Option<JobIngest>,
    // None = 0..profile max_zoom.
    pub zooms: Option<ZoomRange>,
    // None = the store's extent.
    pub bbox: Option<Bbox>,
    // A [[part]] with an ingest bbox: `bbox` and the ingest's are that bbox grown to the tile edges of its first zoom.
    pub detail: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct JobFile {
    #[serde(default)]
    store: PathBuf,
    ingest: Option<JobIngest>,
    #[serde(default)]
    part: Vec<PartFile>,
    bake: BakeFile,
    #[serde(default)]
    resources: Resources,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PartFile {
    store: PathBuf,
    #[serde(deserialize_with = "required")]
    zooms: ZoomRange,
    ingest: Option<JobIngest>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BakeFile {
    out: PathBuf,
    #[serde(deserialize_with = "profile_path")]
    profile: BakeProfile,
    #[serde(default, deserialize_with = "parsed")]
    zooms: Option<ZoomRange>,
    #[serde(default, deserialize_with = "parsed")]
    bbox: Option<Bbox>,
    #[serde(default = "on")]
    check_union: bool,
    #[serde(default = "on")]
    check_seams: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobIngest {
    // A release base URL or a local hive directory; None = the latest Overture release.
    pub source: Option<String>,
    // None = the whole source.
    #[serde(default, deserialize_with = "parsed")]
    pub bbox: Option<Bbox>,
    // None = the embedded default settings.
    pub settings: Option<PathBuf>,
    #[serde(default)]
    pub verify: bool,
    // Keeps downloaded byte ranges under `resources.cache_dir`, so a re-ingest reads them locally.
    #[serde(default = "on")]
    pub cache: bool,
    #[serde(default)]
    pub columns: IngestColumns,
    // A terrarium tile set's base URL, files `{base}/{z}/{x}/{y}.png`; None = `kiln_ingest::ELEVATION_URL`.
    pub elevation: Option<String>,
    // Daylight land cover's base URL, `{base}/low.shp` and `.dbf`; None = `kiln_ingest::LANDCOVER_URL`.
    pub landcover: Option<String>,
    // Natural Earth's archives' base URL; None = `kiln_ingest::NATURAL_EARTH_URL`.
    pub natural_earth: Option<String>,
}

// Which of the settings' datasets and columns ingest reads: those the profile can read, or all.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IngestColumns {
    #[default]
    Profile,
    All,
}

#[derive(Clone, Debug, PartialEq)]
pub struct JobBake {
    pub out: PathBuf,
    // A job file names a path; the other forms are for code.
    pub profile: BakeProfile,
    pub check_union: bool,
    pub check_seams: bool,
}

fn on() -> bool {
    true
}

#[derive(Clone, Debug, PartialEq)]
pub enum BakeProfile {
    Path(PathBuf),
    // Compiled against the registry the run binds with.
    Source(ProfileSource),
    // Already compiled; its functions must exist in the run's registry.
    Compiled(Profile),
}

impl Job {
    pub fn new(store: impl Into<PathBuf>, out: impl Into<PathBuf>, profile: BakeProfile) -> Job {
        Job {
            parts: vec![JobPart {
                store: store.into(),
                ingest: None,
                zooms: None,
                bbox: None,
                detail: false,
            }],
            bake: JobBake {
                out: out.into(),
                profile,
                check_union: true,
                check_seams: true,
            },
            resources: Resources::default(),
        }
    }

    // Relative paths in the file, the source directory included, resolve against the file's directory.
    pub fn load(path: impl AsRef<Path>) -> Result<Job> {
        let path = path.as_ref();
        let origin = path.display().to_string();
        let text = std::fs::read_to_string(path).map_err(|source| Error::Read {
            path: path.to_owned(),
            source,
        })?;
        let file: JobFile = toml::from_str(&text).map_err(|source| Error::Parse {
            origin: origin.clone(),
            source,
        })?;
        let invalid = |message| Error::Invalid {
            origin: origin.clone(),
            message,
        };
        let home = kiln_home().map_err(invalid)?;
        let mut job = from_file(file, path, &home).map_err(invalid)?;
        validate(&job).map_err(invalid)?;
        job.resources
            .cache_dir
            .get_or_insert_with(|| home.join("cache"));
        let base = path.parent().unwrap_or(Path::new(""));
        for ingest in job.parts.iter_mut().filter_map(|p| p.ingest.as_mut()) {
            if let Some(source) = &mut ingest.source
                && !source.contains("://")
            {
                *source = base.join(&*source).display().to_string();
            }
        }
        let profile = match &mut job.bake.profile {
            BakeProfile::Path(p) => Some(p),
            _ => None,
        };
        let paths = [&mut job.bake.out]
            .into_iter()
            .chain(
                job.parts
                    .iter_mut()
                    .filter_map(|p| p.ingest.as_mut()?.settings.as_mut()),
            )
            .chain(profile)
            .chain(job.resources.work_dir.as_mut());
        for p in paths {
            *p = base.join(&*p);
        }
        if let Some(cache) = &mut job.resources.cache_dir
            && cache.is_relative()
        {
            *cache = base.join(&*cache);
        }
        apart(&job)
            .and_then(|()| alike(&job))
            .map_err(|message| Error::Invalid {
                origin: path.display().to_string(),
                message,
            })?;
        Ok(job)
    }
}

fn from_file(file: JobFile, path: &Path, home: &Path) -> Result<Job, String> {
    let bake = JobBake {
        out: file.bake.out,
        profile: file.bake.profile,
        check_union: file.bake.check_union,
        check_seams: file.bake.check_seams,
    };
    let parts = if file.part.is_empty() {
        vec![JobPart {
            store: resolve_store(&file.store, path, home)?,
            ingest: file.ingest,
            zooms: file.bake.zooms,
            bbox: file.bake.bbox,
            detail: false,
        }]
    } else {
        let single = [
            (!file.store.as_os_str().is_empty(), "store"),
            (file.ingest.is_some(), "[ingest]"),
            (file.bake.zooms.is_some(), "bake.zooms"),
            (file.bake.bbox.is_some(), "bake.bbox"),
        ];
        if let Some((_, key)) = single.iter().find(|(set, _)| *set) {
            return Err(format!("{key} belongs to a [[part]] in a job with parts"));
        }
        let mut parts = parts(file.part)?;
        for p in &mut parts {
            p.store = resolve_store(&p.store, path, home)?;
        }
        let mut seen = BTreeSet::new();
        if let Some(p) = parts.iter().find(|p| !seen.insert(&p.store)) {
            return Err(format!(
                "two parts share the store {}; each part ingests into its own",
                p.store.display()
            ));
        }
        parts
    };
    Ok(Job {
        parts,
        bake,
        resources: file.resources,
    })
}

// One part is a plain bake, as the single form. Of several, exactly one base part, with no ingest bbox, from zoom 0;
// every detail part from one past the base's last zoom, its bbox snapped out to that zoom's tile grid, apart from
// every other.
fn parts(mut file: Vec<PartFile>) -> Result<Vec<JobPart>, String> {
    if let [_] = file[..] {
        let p = file.remove(0);
        return Ok(vec![JobPart {
            store: p.store,
            ingest: p.ingest,
            zooms: Some(p.zooms),
            bbox: None,
            detail: false,
        }]);
    }
    let bbox = |p: &PartFile| p.ingest.as_ref().and_then(|i| i.bbox);
    let name = |p: &PartFile| p.store.display().to_string();
    let bases: Vec<&PartFile> = file.iter().filter(|p| bbox(p).is_none()).collect();
    if let [a, b, ..] = bases[..] {
        return Err(format!(
            "parts {} and {} both have no ingest.bbox; only the base part covers the whole world",
            name(a),
            name(b)
        ));
    }
    let first = match bases.first() {
        Some(b) if b.zooms.min != 0 => {
            return Err(format!(
                "the base part {} has zooms {}..{}; it starts at zoom 0",
                name(b),
                b.zooms.min,
                b.zooms.max
            ));
        }
        Some(b) => b.zooms.max + 1,
        None => {
            return Err(format!(
                "a part with a bbox needs a base part, one with no ingest.bbox; parts {} all have one",
                file.iter().map(name).collect::<Vec<_>>().join(", ")
            ));
        }
    };
    let mut boxes: Vec<(String, [u32; 4])> = Vec::new();
    let mut out = Vec::with_capacity(file.len());
    for p in file {
        let Some(b) = bbox(&p) else {
            out.push(JobPart {
                store: p.store,
                ingest: p.ingest,
                zooms: Some(p.zooms),
                bbox: None,
                detail: false,
            });
            continue;
        };
        if p.zooms.min != first {
            return Err(format!(
                "the detail part {} has zooms {}..{}; it starts at zoom {first}, one past the base part's last",
                name(&p),
                p.zooms.min,
                p.zooms.max
            ));
        }
        let (tiles, snapped) = snap(b, first);
        if let Some((other, _)) = boxes.iter().find(|(_, t)| overlap(*t, tiles)) {
            return Err(format!(
                "the detail parts {other} and {} overlap once their boxes snap to the zoom {first} tile grid",
                name(&p)
            ));
        }
        boxes.push((name(&p), tiles));
        let mut ingest = p.ingest;
        if let Some(i) = &mut ingest {
            i.bbox = Some(snapped);
        }
        out.push(JobPart {
            store: p.store,
            ingest,
            zooms: Some(p.zooms),
            bbox: Some(snapped),
            detail: true,
        });
    }
    Ok(out)
}

// The tiles x0, y0, x1, y1 of zoom `z` the box covers, and the box grown out to their edges.
fn snap(b: Bbox, z: u8) -> ([u32; 4], Bbox) {
    let shift = 32 - u32::from(z);
    let last = (1u64 << z) - 1;
    let (top_left, bottom_right) = (project(b.min_lon, b.max_lat), project(b.max_lon, b.min_lat));
    let tile = |v: u64| (v >> shift).min(last) as u32;
    let (x0, y0) = (tile(top_left.x), tile(u64::from(top_left.y)));
    let x1 = tile(bottom_right.x.saturating_sub(1)).max(x0);
    let y1 = tile(u64::from(bottom_right.y).saturating_sub(1)).max(y0);
    let corner = |x: u32, y: u32| {
        unproject(WorldXY {
            x: u64::from(x) << shift,
            y: (u64::from(y) << shift) as u32,
        })
    };
    let (min_lon, max_lat) = corner(x0, y0);
    let max_lon = corner(x1 + 1, 0).0;
    let min_lat = match u64::from(y1) == last {
        true => -MAX_LAT,
        false => corner(0, y1 + 1).1,
    };
    let snapped = Bbox {
        min_lon,
        min_lat,
        max_lon,
        max_lat,
    };
    ([x0, y0, x1, y1], snapped)
}

fn overlap(a: [u32; 4], b: [u32; 4]) -> bool {
    a[0] <= b[2] && b[0] <= a[2] && a[1] <= b[3] && b[1] <= a[3]
}

fn validate(job: &Job) -> Result<(), String> {
    if job.resources.threads == Some(0) {
        return Err("resources.threads must be at least 1".to_owned());
    }
    if job.resources.memory_mb == Some(0) {
        return Err("resources.memory_mb must be at least 1".to_owned());
    }
    for ingest in job.parts.iter().filter_map(|p| p.ingest.as_ref()) {
        let urls = [
            ("elevation", &ingest.elevation),
            ("landcover", &ingest.landcover),
            ("natural_earth", &ingest.natural_earth),
        ];
        for (key, base) in urls {
            if let Some(base) = base
                && !(base.starts_with("https://") || base.starts_with("http://"))
            {
                return Err(format!(
                    "ingest.{key} = {base:?} must be an http or https base URL"
                ));
            }
        }
    }
    Ok(())
}

pub(crate) fn kiln_home() -> Result<PathBuf, String> {
    if let Some(home) = std::env::var_os("KILN_HOME") {
        return std::path::absolute(home).map_err(|e| format!("KILN_HOME: {e}"));
    }
    std::env::var_os("HOME")
        .map(|home| Path::new(&home).join(".kiln"))
        .ok_or_else(|| "neither KILN_HOME nor HOME is set".to_owned())
}

fn resolve_store(store: &Path, job_file: &Path, home: &Path) -> Result<PathBuf, String> {
    if store.is_absolute() {
        return Ok(store.to_owned());
    }
    let name = if store.as_os_str().is_empty() {
        job_file
            .file_stem()
            .map(Path::new)
            .ok_or_else(|| "the job file has no name to use as the store name".to_owned())?
    } else {
        store
    };
    let mut parts = name.components();
    match (parts.next(), parts.next()) {
        (Some(Component::Normal(name)), None) => Ok(home.join("stores").join(name)),
        _ => Err(format!(
            "store {} must be a single name or an absolute path",
            store.display()
        )),
    }
}

fn apart(job: &Job) -> Result<(), String> {
    let Some(cache) = &job.resources.cache_dir else {
        return Ok(());
    };
    let absolute = |p: &Path| std::path::absolute(p).map_err(|e| format!("{}: {e}", p.display()));
    let cache = absolute(cache)?;
    for part in &job.parts {
        let store = absolute(&part.store)?;
        if cache.starts_with(&store) || store.starts_with(&cache) {
            return Err(format!(
                "resources.cache_dir {} and store {} may not contain one another",
                cache.display(),
                store.display()
            ));
        }
    }
    Ok(())
}

// Every part that ingests reads one settings file and one elevation, land cover and Natural Earth source: the profile
// resolves against one set of keys and the bake reads one elevation.
fn alike(job: &Job) -> Result<(), String> {
    let mut ingests = job
        .parts
        .iter()
        .filter_map(|p| Some((p, p.ingest.as_ref()?)));
    let Some((first, a)) = ingests.next() else {
        return Ok(());
    };
    for (part, b) in ingests {
        let differs = [
            (a.settings != b.settings, "ingest.settings"),
            (a.elevation != b.elevation, "ingest.elevation"),
            (a.landcover != b.landcover, "ingest.landcover"),
            (a.natural_earth != b.natural_earth, "ingest.natural_earth"),
        ];
        if let Some((_, key)) = differs.iter().find(|(d, _)| *d) {
            return Err(format!(
                "parts {} and {} differ in {key}; every part reads the same",
                first.store.display(),
                part.store.display()
            ));
        }
    }
    Ok(())
}

fn profile_path<'de, D: Deserializer<'de>>(d: D) -> Result<BakeProfile, D::Error> {
    PathBuf::deserialize(d).map(BakeProfile::Path)
}

fn parsed<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: FromStr<Err: Display>,
{
    required(d).map(Some)
}

fn required<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: FromStr<Err: Display>,
{
    String::deserialize(d)?
        .parse()
        .map_err(serde::de::Error::custom)
}
