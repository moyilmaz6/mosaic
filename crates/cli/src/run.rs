use std::borrow::Cow;
use std::fs;
use std::path::{Path, PathBuf};

use kiln_bake::BakeOptions;
use kiln_core::DatasetId;
use kiln_core::Pool;
use kiln_core::report::Run;
use kiln_expr::Registry;
use kiln_ingest::{IngestOptions, Release, Source};
use kiln_profile::{Keys, Profile};
use kiln_settings::{IngestSettings, KeyColumns};
use kiln_store::{Manifest, Store};

use crate::job::{BakeProfile, Job};
use crate::{Error, Result};

include!(concat!(env!("OUT_DIR"), "/build_id.rs"));

// In the store directory; a dot name, so rewriting the store leaves it to us.
const STAMP: &str = ".kiln-ingest";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    // False when the job has no [ingest], or the store was already current.
    pub ingested: bool,
    pub archive: PathBuf,
    pub bake_report: PathBuf,
    // Some only when ingest ran.
    pub ingest_report: Option<PathBuf>,
}

pub fn latest_release() -> Result<Release> {
    Ok(kiln_ingest::latest_release()?)
}

pub fn run(job: &Job) -> Result<Outcome> {
    run_with(job, &Registry::builtin())
}

// Runs on a thread pool of its own sized by the job's resources, so calls may repeat or overlap.
pub fn run_with(job: &Job, registry: &Registry) -> Result<Outcome> {
    let pool = Pool::new(job.resources.threads())?;
    pool.install(|| execute(job, registry))
}

// Prints what the job's profile does to its store: per layer and zoom, the classes kept, the residual
// expressions and the output columns.
pub fn explain(job: &Job) -> Result<String> {
    explain_with(job, &Registry::builtin())
}

pub fn explain_with(job: &Job, registry: &Registry) -> Result<String> {
    let settings = settings(job)?;
    let profile = resolve(job, settings.as_ref(), registry)?;
    let store = Store::open(&job.store)?;
    Ok(kiln_bake::explain(&profile, &store, registry)?)
}

// The job's ingest settings, loaded and checked; None when it has no [ingest].
fn settings(job: &Job) -> Result<Option<IngestSettings>> {
    let ingest = job.ingest.as_ref();
    Ok(ingest
        .map(|i| kiln_ingest::load_settings(i.settings.as_deref()))
        .transpose()?)
}

// Compiles the job's profile with the keys its store will have: the ingest settings' when the job
// ingests, else the store's.
fn resolve<'a>(
    job: &'a Job,
    settings: Option<&IngestSettings>,
    registry: &Registry,
) -> Result<Cow<'a, Profile>> {
    let store_keys = || -> Result<Keys> {
        Ok(match settings {
            Some(s) => keys(s.datasets.iter().map(|(id, d)| (id, &d.key))),
            None => keys(
                Manifest::read(&job.store)?
                    .datasets
                    .iter()
                    .map(|(id, d)| (id, &d.key)),
            ),
        })
    };
    Ok(match &job.bake.profile {
        BakeProfile::Default => Cow::Owned(Profile::load_with(None, registry, &store_keys()?)?),
        BakeProfile::Path(path) => {
            Cow::Owned(Profile::load_with(Some(path), registry, &store_keys()?)?)
        }
        BakeProfile::Source(source) => {
            let origin = format!("<source {}>", source.name);
            Cow::Owned(Profile::compile_with(
                source.clone(),
                &origin,
                registry,
                &store_keys()?,
            )?)
        }
        BakeProfile::Compiled(profile) => Cow::Borrowed(profile),
    })
}

fn keys<'k>(datasets: impl Iterator<Item = (&'k DatasetId, &'k KeyColumns)>) -> Keys {
    datasets
        .filter(|(_, key)| !key.is_unset())
        .map(|(&id, key)| (id, key.roles().map(|r| r.map(str::to_owned))))
        .collect()
}

fn execute(job: &Job, registry: &Registry) -> Result<Outcome> {
    let settings = settings(job)?;
    let profile = resolve(job, settings.as_ref(), registry)?;
    let mut ingest_report = None;
    if let (Some(ingest), Some(settings)) = (&job.ingest, &settings) {
        let source = if ingest.is_latest() {
            Source::Url(kiln_ingest::latest_release()?.base_url)
        } else {
            match ingest.source.parse() {
                Ok(source) => source,
                Err(never) => match never {},
            }
        };
        let ingest = IngestOptions {
            source,
            store: job.store.clone(),
            bbox: ingest.bbox,
            settings: ingest.settings.clone(),
            verify: ingest.verify,
            resources: job.resources.clone(),
        };
        let stamp = ingest.store.join(STAMP);
        let fingerprint = ingest_fingerprint(&ingest, settings)?;
        if fs::read(&stamp).is_ok_and(|s| s == fingerprint.as_bytes()) {
            eprintln!("ingest skipped: {} is current", ingest.store.display());
        } else {
            if let Err(e) = fs::remove_file(&stamp)
                && e.kind() != std::io::ErrorKind::NotFound
            {
                return Err(io(&stamp, e));
            }
            ingest_report = Some(with_report(&ingest.store, |run| {
                Ok(kiln_ingest::run(&ingest, run)?)
            })?);
            fs::write(&stamp, fingerprint.as_bytes()).map_err(|e| io(&stamp, e))?;
        }
    }
    let bake = BakeOptions {
        store: job.store.clone(),
        out: job.bake.out.clone(),
        zooms: job.bake.zooms,
        bbox: job.bake.bbox,
        resources: job.resources.clone(),
        check_union: job.bake.check_union,
    };
    let bake_report = with_report(&bake.out, |run| {
        Ok(kiln_bake::bake(&bake, &profile, registry, run)?)
    })?;
    Ok(Outcome {
        ingested: ingest_report.is_some(),
        archive: bake.out,
        bake_report,
        ingest_report,
    })
}

fn io(path: &Path, source: std::io::Error) -> Error {
    Error::Io {
        path: path.to_owned(),
        source,
    }
}

// Everything that decides the store's bytes: store format, store-crate code, parsed settings, source and bbox.
fn ingest_fingerprint(opts: &IngestOptions, settings: &IngestSettings) -> Result<blake3::Hash> {
    // Local directory sources are assumed immutable: identified by canonical path, not content.
    let source = match &opts.source {
        Source::Url(url) => url.clone(),
        Source::Dir(dir) => fs::canonicalize(dir)
            .map_err(|e| io(dir, e))?
            .display()
            .to_string(),
    };
    let settings = settings.canonical();
    let mut h = blake3::Hasher::new();
    for part in [
        &kiln_store::FORMAT.to_le_bytes()[..],
        &INGEST_CODE_ID[..],
        settings.as_bytes(),
        source.as_bytes(),
        format!("{:?}", opts.bbox).as_bytes(),
    ] {
        h.update(&(part.len() as u64).to_le_bytes());
        h.update(part);
    }
    Ok(h.finalize())
}

// Runs one stage and writes its report to `<target>.report.json`, returning that path.
fn with_report(target: &Path, f: impl FnOnce(&mut Run) -> Result<()>) -> Result<PathBuf> {
    let command = std::env::args().collect::<Vec<_>>().join(" ");
    let mut run = Run::new(&command, BUILD_ID);
    f(&mut run)?;
    let mut path = target.components().as_path().as_os_str().to_owned();
    path.push(".report.json");
    let path = PathBuf::from(path);
    run.finish(&path).map_err(|e| io(&path, e))?;
    Ok(path)
}
