use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use kiln_core::{Bbox, Resources, ZoomRange};
use kiln_profile::{Profile, ProfileSource};
use serde::{Deserialize, Deserializer};

use crate::{Error, Result};

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Job {
    pub store: PathBuf,
    // None = bake the existing store as it is, with no ingest and no fingerprint check.
    pub ingest: Option<JobIngest>,
    pub bake: JobBake,
    #[serde(default)]
    pub resources: Resources,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobIngest {
    // "latest", a release base URL, or a local hive directory.
    pub source: String,
    // None = the whole source.
    #[serde(default, deserialize_with = "parsed")]
    pub bbox: Option<Bbox>,
    // None = the embedded default settings.
    pub settings: Option<PathBuf>,
    #[serde(default)]
    pub verify: bool,
    // Keep downloaded byte ranges under `resources.cache_dir`, so a re-ingest of the same files reads them locally.
    #[serde(default)]
    pub cache: bool,
    #[serde(default)]
    pub columns: IngestColumns,
}

// Which of the settings' datasets and columns ingest reads: those the profile can read, or all.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IngestColumns {
    #[default]
    Profile,
    All,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobBake {
    pub out: PathBuf,
    // A job file names a path or nothing; the other forms are for code.
    #[serde(default, deserialize_with = "profile_path")]
    pub profile: BakeProfile,
    // None = 0..profile max_zoom.
    #[serde(default, deserialize_with = "parsed")]
    pub zooms: Option<ZoomRange>,
    // None = the store's extent.
    #[serde(default, deserialize_with = "parsed")]
    pub bbox: Option<Bbox>,
    // Every union result is checked for validity.
    #[serde(default = "on")]
    pub check_union: bool,
}

fn on() -> bool {
    true
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum BakeProfile {
    #[default]
    Default,
    Path(PathBuf),
    // Compiled against the registry the run binds with.
    Source(ProfileSource),
    // Already compiled; its functions must exist in the run's registry.
    Compiled(Profile),
}

impl Job {
    pub fn new(store: impl Into<PathBuf>, out: impl Into<PathBuf>) -> Job {
        Job {
            store: store.into(),
            ingest: None,
            bake: JobBake {
                out: out.into(),
                profile: BakeProfile::Default,
                zooms: None,
                bbox: None,
                check_union: true,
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
        let mut job: Job = toml::from_str(&text).map_err(|source| Error::Parse {
            origin: origin.clone(),
            source,
        })?;
        validate(&job).map_err(|message| Error::Invalid { origin, message })?;
        let base = path.parent().unwrap_or(Path::new(""));
        if let Some(ingest) = &mut job.ingest
            && !ingest.is_latest()
            && !ingest.source.contains("://")
        {
            ingest.source = base.join(&ingest.source).display().to_string();
        }
        let profile = match &mut job.bake.profile {
            BakeProfile::Path(p) => Some(p),
            _ => None,
        };
        let paths = [&mut job.store, &mut job.bake.out]
            .into_iter()
            .chain(job.ingest.as_mut().and_then(|i| i.settings.as_mut()))
            .chain(profile)
            .chain(job.resources.work_dir.as_mut())
            .chain(job.resources.cache_dir.as_mut());
        for p in paths {
            *p = base.join(&*p);
        }
        apart(&job).map_err(|message| Error::Invalid {
            origin: path.display().to_string(),
            message,
        })?;
        Ok(job)
    }
}

impl JobIngest {
    pub fn is_latest(&self) -> bool {
        self.source == "latest"
    }
}

fn validate(job: &Job) -> Result<(), String> {
    if job.resources.threads == Some(0) {
        return Err("resources.threads must be at least 1".to_owned());
    }
    if job.resources.memory_mb == Some(0) {
        return Err("resources.memory_mb must be at least 1".to_owned());
    }
    if job.ingest.as_ref().is_some_and(|i| i.cache) && job.resources.cache_dir.is_none() {
        return Err("ingest.cache = true needs resources.cache_dir".to_owned());
    }
    Ok(())
}

// The cache and the store may not contain one another: a rebuild would delete the cache, or a first run refuse its store.
fn apart(job: &Job) -> Result<(), String> {
    let Some(cache) = &job.resources.cache_dir else {
        return Ok(());
    };
    let absolute = |p: &Path| std::path::absolute(p).map_err(|e| format!("{}: {e}", p.display()));
    let (cache, store) = (absolute(cache)?, absolute(&job.store)?);
    if cache.starts_with(&store) || store.starts_with(&cache) {
        return Err(format!(
            "resources.cache_dir {} and store {} may not contain one another",
            cache.display(),
            store.display()
        ));
    }
    Ok(())
}

fn profile_path<'de, D: Deserializer<'de>>(d: D) -> Result<BakeProfile, D::Error> {
    Ok(Option::<PathBuf>::deserialize(d)?.map_or(BakeProfile::Default, BakeProfile::Path))
}

// A value written in its FromStr form, as on the command line: "0..15", "minlon,minlat,maxlon,maxlat".
fn parsed<'de, D, T>(d: D) -> Result<Option<T>, D::Error>
where
    D: Deserializer<'de>,
    T: FromStr<Err: Display>,
{
    String::deserialize(d)?
        .parse()
        .map(Some)
        .map_err(serde::de::Error::custom)
}
