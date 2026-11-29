use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use kiln_bake::BakeOptions;
use kiln_core::Pool;
use kiln_core::report::Run;
use kiln_core::{DatasetId, GAP_M, Role, SPLIT_ZOOM, elevation_file};
use kiln_expr::Registry;
use kiln_ingest::{IngestOptions, Release, Source};
use kiln_profile::{Keys, Profile};
use kiln_settings::{IngestSettings, KeyColumns};
use kiln_store::{DatasetManifest, Manifest, Store, StoreError};

use crate::job::{BakeProfile, IngestColumns, Job, JobIngest, kiln_home};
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
    let mut out = String::new();
    if let (Some(ingest), Some(loaded)) = (&job.ingest, &settings) {
        let reads = profile.reads(registry, &keys_of(loaded))?;
        let effective = effective(ingest, loaded, &reads);
        out += &ingest_columns(&effective);
        let stored = match Manifest::read(&job.store) {
            Ok(manifest) => manifest.datasets,
            Err(StoreError::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound => {
                BTreeMap::new()
            }
            Err(e) => return Err(e.into()),
        };
        let lacks = store_lacks(&effective, &stored, &reads);
        if !lacks.is_empty() {
            out += &format!("store lacks {}; `kiln run` re-ingests\n", lacks.join(", "));
            return Ok(out);
        }
    }
    let store = Store::open(&job.store)?;
    out += &kiln_bake::explain(&profile, &store, registry)?;
    if let Some(r) = &profile.relief {
        let bake = bake_options(job)?;
        let files = kiln_bake::elevation_tiles(&bake, &profile)?;
        let held = files
            .iter()
            .filter(|&&t| elevation_file(&bake.elevation, t).is_file())
            .count();
        out += &format!(
            "\n{} (relief), zooms {}..={}, {} cells\n  elevation: reads {} source files, {held} held in {}\n",
            r.name,
            r.min_zoom,
            r.max_zoom,
            r.cells,
            files.len(),
            bake.elevation.display()
        );
    }
    Ok(out)
}

fn bake_options(job: &Job) -> Result<BakeOptions> {
    let home = kiln_home().map_err(|message| Error::Invalid {
        origin: "kiln home".to_owned(),
        message,
    })?;
    Ok(BakeOptions {
        store: job.store.clone(),
        out: job.bake.out.clone(),
        zooms: job.bake.zooms,
        bbox: job.bake.bbox,
        resources: job.resources.clone(),
        check_union: job.bake.check_union,
        check_seams: job.bake.check_seams,
        elevation: home.join("elevation"),
    })
}

fn effective(ingest: &JobIngest, loaded: &IngestSettings, reads: &Reads) -> IngestSettings {
    match ingest.columns {
        IngestColumns::Profile => loaded.for_profile(reads),
        IngestColumns::All => loaded.clone(),
    }
}

type Reads = BTreeMap<DatasetId, BTreeSet<String>>;

fn keys_of(settings: &IngestSettings) -> Keys {
    keys(settings.datasets.iter().map(|(id, d)| (id, &d.key)))
}

fn ingest_columns(settings: &IngestSettings) -> String {
    let mut out = String::from("ingest columns\n");
    for (id, ds) in &settings.datasets {
        let paths: Vec<&str> = ds
            .attributes
            .iter()
            .chain(&ds.range_attributes)
            .map(|a| a.path.as_str())
            .chain(ds.ancestors.iter().map(String::as_str))
            .collect();
        let label = if ds.label { " + label" } else { "" };
        let centre = if ds.centre.is_some() { " + centre" } else { "" };
        out += &format!("  {id}{label}{centre}: {}\n", paths.join(", "));
    }
    out
}

fn store_lacks(
    settings: &IngestSettings,
    stored: &BTreeMap<DatasetId, DatasetManifest>,
    reads: &Reads,
) -> Vec<String> {
    let mut lacks = Vec::new();
    for (&id, names) in reads {
        let Some(s) = settings.datasets.get(&id.source()) else {
            continue;
        };
        let enabled = match id.role {
            Role::Native => true,
            Role::Label => s.label,
            Role::Centre => s.centre.is_some(),
        };
        let derived = [SPLIT_ZOOM, GAP_M]
            .into_iter()
            .filter(|_| s.centre.is_some());
        let listed: BTreeSet<&str> = s
            .attributes
            .iter()
            .chain(&s.range_attributes)
            .map(|a| a.path.as_str())
            .chain(s.ancestors.iter().map(String::as_str))
            .chain(derived)
            .collect();
        let Some(d) = stored.get(&id) else {
            if enabled {
                lacks.push(id.to_string());
            }
            continue;
        };
        for name in names.iter().filter(|n| listed.contains(n.as_str())) {
            let held = d.attributes.iter().any(|a| a.path == *name) || d.absent.contains(name);
            if !held {
                lacks.push(format!("{id}.{name}"));
            }
        }
    }
    lacks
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
            Some(s) => keys_of(s),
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
    if let (Some(ingest), Some(loaded)) = (&job.ingest, &settings) {
        let reads = profile.reads(registry, &keys_of(loaded))?;
        let settings = effective(ingest, loaded, &reads);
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
            settings,
            cache: ingest.cache,
            verify: ingest.verify,
            resources: job.resources.clone(),
        };
        let stamp = ingest.store.join(STAMP);
        let fingerprint = ingest_fingerprint(&ingest)?;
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
    let bake = bake_options(job)?;
    let elevation = job.ingest.as_ref().and_then(|i| i.elevation.as_deref());
    let bake_report = with_report(&bake.out, |run| {
        if let Some(base) = elevation.filter(|_| profile.relief.is_some()) {
            let tiles = kiln_bake::elevation_tiles(&bake, &profile)?;
            kiln_ingest::fetch_elevation(base, &bake.elevation, &tiles, run)?;
        }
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

fn ingest_fingerprint(opts: &IngestOptions) -> Result<blake3::Hash> {
    // Local directory sources are assumed immutable: identified by canonical path, not content.
    let source = match &opts.source {
        Source::Url(url) => url.clone(),
        Source::Dir(dir) => fs::canonicalize(dir)
            .map_err(|e| io(dir, e))?
            .display()
            .to_string(),
    };
    let settings = opts.settings.canonical();
    let mut h = blake3::Hasher::new();
    for part in [
        &kiln_store::FORMAT.to_le_bytes()[..],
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

#[cfg(test)]
mod tests {
    use super::*;

    // green-menu's examples encode the national transliteration standards; nothing else in cargo test runs them.
    #[test]
    fn green_menu_examples_pass() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/green-menu.toml");
        let keys = keys_of(&IngestSettings::load(None).unwrap());
        Profile::load_with(Some(&path), &Registry::builtin(), &keys)
            .unwrap_or_else(|e| panic!("{e}"));
    }
}
