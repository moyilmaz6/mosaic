use std::fmt::Display;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use kiln_core::{Bbox, Resources, ZoomRange};
use serde::{Deserialize, Deserializer};

use crate::SettingsError;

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
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JobBake {
    pub out: PathBuf,
    // None = the embedded default profile.
    pub profile: Option<PathBuf>,
    // None = 0..profile max_zoom.
    #[serde(default, deserialize_with = "parsed")]
    pub zooms: Option<ZoomRange>,
    // None = the store's extent.
    #[serde(default, deserialize_with = "parsed")]
    pub bbox: Option<Bbox>,
}

impl Job {
    // Relative paths in the file, the source directory included, resolve against the file's directory.
    pub fn load(path: &Path) -> Result<Job, SettingsError> {
        let (origin, text) = crate::read_text(Some(path), "")?;
        let mut job: Job = crate::parse(&origin, &text, validate)?;
        let base = path.parent().unwrap_or(Path::new(""));
        if let Some(ingest) = &mut job.ingest
            && !ingest.is_latest()
            && !ingest.source.contains("://")
        {
            ingest.source = base.join(&ingest.source).display().to_string();
        }
        let paths = [&mut job.store, &mut job.bake.out]
            .into_iter()
            .chain(job.ingest.as_mut().and_then(|i| i.settings.as_mut()))
            .chain(job.bake.profile.as_mut())
            .chain(job.resources.work_dir.as_mut());
        for p in paths {
            *p = base.join(&*p);
        }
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
    Ok(())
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
