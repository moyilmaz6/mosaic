use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use kiln_bake::{BakeOptions, BakePart};
use kiln_core::report::Run;
use kiln_core::{
    ALTITUDE, ALTITUDE_ZOOM, DataType, DatasetId, GAP_M, Role, SPLIT_ZOOM, elevation_file,
};
use kiln_core::{Pool, ZoomRange};
use kiln_expr::Registry;
use kiln_ingest::{IngestOptions, Release, Source};
use kiln_profile::{Keys, Profile};
use kiln_settings::{IngestSettings, KeyColumns};
use kiln_store::{DatasetManifest, Manifest, Store, StoreError};

use crate::job::{BakeProfile, IngestColumns, Job, JobIngest, JobPart, kiln_home};
use crate::{Error, Result};

include!(concat!(env!("OUT_DIR"), "/build_id.rs"));

const STAMP: &str = ".kiln-ingest";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    // False when no part has [ingest], or every store was already current.
    pub ingested: bool,
    pub archive: PathBuf,
    pub bake_report: PathBuf,
    // One per part whose ingest ran.
    pub ingest_reports: Vec<PathBuf>,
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

// Per layer and zoom of the job's profile: the classes kept, the residual expressions and the output columns.
pub fn explain(job: &Job) -> Result<String> {
    explain_with(job, &Registry::builtin())
}

pub fn explain_with(job: &Job, registry: &Registry) -> Result<String> {
    let settings = settings(job)?;
    let profile = resolve(job, &settings, registry)?;
    let mut out = String::new();
    let mut lacking = false;
    for (i, (part, loaded)) in job.parts.iter().zip(&settings).enumerate() {
        if job.parts.len() > 1 {
            let z = zooms_of(part, &profile);
            let gap = if i > 0 { "\n" } else { "" };
            out += &format!(
                "{gap}part {}, zooms {}..{}\n",
                part.store.display(),
                z.min,
                z.max
            );
        }
        if let (Some(ingest), Some(loaded)) = (&part.ingest, loaded) {
            let reads = profile.reads(registry, &keys_of(loaded), zooms_of(part, &profile))?;
            let effective = effective(ingest, loaded, &reads);
            out += &ingest_columns(&effective);
            let stored = match Manifest::read(&part.store) {
                Ok(manifest) => manifest.datasets,
                Err(StoreError::Io { source, .. })
                    if source.kind() == std::io::ErrorKind::NotFound =>
                {
                    BTreeMap::new()
                }
                Err(e) => return Err(e.into()),
            };
            let lacks = store_lacks(&effective, &stored, &reads);
            if !lacks.is_empty() {
                out += &format!("store lacks {}; `kiln run` re-ingests\n", lacks.join(", "));
                lacking = true;
                continue;
            }
        }
        let store = Store::open(&part.store)?;
        out += &kiln_bake::explain(&profile, &store, registry, zooms_of(part, &profile))?;
    }
    if lacking {
        return Ok(out);
    }
    let bake = bake_options(job)?;
    let files = kiln_bake::elevation_tiles(&bake, &profile)?;
    if let Some(r) = &profile.relief {
        out += &format!(
            "\n{} (relief), zooms {}..={}, {} cells\n",
            r.name, r.min_zoom, r.max_zoom, r.cells
        );
    }
    if !files.is_empty() {
        let relief_reads = profile.relief.as_ref().is_some_and(|r| {
            job.parts.iter().any(|p| {
                p.zooms
                    .is_none_or(|z| r.min_zoom <= z.max && r.max_zoom >= z.min)
            })
        });
        if !relief_reads {
            out += &format!("\n{ALTITUDE}, zoom {ALTITUDE_ZOOM}\n");
        }
        let held = files
            .iter()
            .filter(|&&t| elevation_file(&bake.elevation, t).is_file())
            .count();
        out += &format!(
            "  elevation: reads {} source files, {held} held in {}\n",
            files.len(),
            bake.elevation.display()
        );
    }
    Ok(out)
}

fn home() -> Result<PathBuf> {
    kiln_home().map_err(|message| Error::Invalid {
        origin: "kiln home".to_owned(),
        message,
    })
}

fn bake_options(job: &Job) -> Result<BakeOptions> {
    let home = home()?;
    Ok(BakeOptions {
        out: job.bake.out.clone(),
        parts: job
            .parts
            .iter()
            .map(|p| BakePart {
                store: p.store.clone(),
                zooms: p.zooms,
                bbox: p.bbox,
                detail: p.detail,
            })
            .collect(),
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
            .chain(ds.natural_earth.iter().map(String::as_str))
            .collect();
        let label = match (ds.label, ds.label_only) {
            (true, true) => " label only",
            (true, false) => " + label",
            _ => "",
        };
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
            Role::Native => !s.label_only,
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
            .chain(s.natural_earth.iter().map(String::as_str))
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

// Per part, its ingest's settings.
fn settings(job: &Job) -> Result<Vec<Option<IngestSettings>>> {
    job.parts
        .iter()
        .map(|p| {
            Ok(p.ingest
                .as_ref()
                .map(|i| kiln_ingest::load_settings(i.settings.as_deref()))
                .transpose()?)
        })
        .collect()
}

fn zooms_of(part: &JobPart, profile: &Profile) -> ZoomRange {
    part.zooms.unwrap_or(ZoomRange {
        min: 0,
        max: profile.max_zoom,
    })
}

// Against the keys of the first part's settings, else of its store.
fn resolve<'a>(
    job: &'a Job,
    settings: &[Option<IngestSettings>],
    registry: &Registry,
) -> Result<Cow<'a, Profile>> {
    let store_keys = || -> Result<Keys> {
        let first = job.parts.first().ok_or_else(|| Error::Invalid {
            origin: "job".to_owned(),
            message: "a job has at least one part".to_owned(),
        })?;
        Ok(match settings.first().and_then(Option::as_ref) {
            Some(s) => keys_of(s),
            None => keys(
                Manifest::read(&first.store)?
                    .datasets
                    .iter()
                    .map(|(id, d)| (id, &d.key)),
            ),
        })
    };
    Ok(match &job.bake.profile {
        BakeProfile::Path(path) => Cow::Owned(Profile::load_with(path, registry, &store_keys()?)?),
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
    let profile = resolve(job, &settings, registry)?;
    let mut ingest_reports = Vec::new();
    let mut offline = Vec::new();
    let mut latest: Option<Result<Release, String>> = None;
    for (part, loaded) in job.parts.iter().zip(&settings) {
        let (Some(job_ingest), Some(loaded)) = (&part.ingest, loaded) else {
            continue;
        };
        let source = match &job_ingest.source {
            Some(source) => match source.parse() {
                Ok(source) => Some(source),
                Err(never) => match never {},
            },
            None => match latest
                .get_or_insert_with(|| kiln_ingest::latest_release().map_err(|e| e.to_string()))
            {
                Ok(release) => Some(Source::Url(release.base_url.clone())),
                Err(e) if Manifest::read(&part.store).is_ok() => {
                    let why = format!(
                        "the latest Overture release cannot be resolved ({e}); {} is baked as it is",
                        part.store.display()
                    );
                    eprintln!("ingest skipped: {why}");
                    offline.push(why);
                    None
                }
                Err(e) => {
                    return Err(Error::Invalid {
                        origin: "ingest".to_owned(),
                        message: format!(
                            "the latest Overture release cannot be resolved ({e}), and {} holds no store to bake",
                            part.store.display()
                        ),
                    });
                }
            },
        };
        if let Some(source) = source {
            ingest_reports.extend(ingest(
                job, part, job_ingest, loaded, &profile, registry, source,
            )?);
        }
    }
    let releases = job
        .parts
        .iter()
        .map(|p| Ok((p.store.clone(), Manifest::read(&p.store)?.release)))
        .collect::<Result<Vec<_>>>()?;
    let bake = bake_options(job)?;
    let elevation = job
        .parts
        .iter()
        .find_map(|p| p.ingest.as_ref()?.elevation.as_deref())
        .unwrap_or(kiln_ingest::ELEVATION_URL);
    let bake_report = with_report(&bake.out, |run| {
        if let Some((_, release)) = releases.first() {
            run.set_release(release.clone());
        }
        for (store, release) in releases.iter().skip(1) {
            if Some(release) != releases.first().map(|r| &r.1) {
                run.add_note(format!("{} holds release {release}", store.display()));
            }
        }
        for why in offline {
            run.add_note(format!("ingest skipped: {why}"));
        }
        let tiles = kiln_bake::elevation_tiles(&bake, &profile)?;
        if !tiles.is_empty() {
            kiln_ingest::fetch_elevation(elevation, &bake.elevation, &tiles, run)?;
        }
        Ok(kiln_bake::bake(&bake, &profile, registry, run)?)
    })?;
    Ok(Outcome {
        ingested: !ingest_reports.is_empty(),
        archive: bake.out,
        bake_report,
        ingest_reports,
    })
}

fn ingest(
    job: &Job,
    part: &JobPart,
    job_ingest: &JobIngest,
    loaded: &IngestSettings,
    profile: &Profile,
    registry: &Registry,
    source: Source,
) -> Result<Option<PathBuf>> {
    let reads = profile.reads(registry, &keys_of(loaded), zooms_of(part, profile))?;
    let settings = effective(job_ingest, loaded, &reads);
    let reads_landcover = settings
        .datasets
        .keys()
        .any(|id| id.ty == DataType::DaylightLandcover);
    let landcover = reads_landcover.then(|| {
        job_ingest
            .landcover
            .as_deref()
            .unwrap_or(kiln_ingest::LANDCOVER_URL)
    });
    let reads_natural_earth = settings
        .datasets
        .iter()
        .any(|(id, ds)| id.ty == DataType::NaturalEarth || !ds.natural_earth.is_empty());
    let natural_earth = reads_natural_earth.then(|| {
        job_ingest
            .natural_earth
            .as_deref()
            .unwrap_or(kiln_ingest::NATURAL_EARTH_URL)
    });
    let ingest = IngestOptions {
        source,
        store: part.store.clone(),
        bbox: job_ingest.bbox,
        settings,
        cache: job_ingest.cache,
        verify: job_ingest.verify,
        resources: job.resources.clone(),
        landcover: home()?.join("landcover"),
        natural_earth: home()?.join("natural_earth"),
    };
    let stamp = ingest.store.join(STAMP);
    let fingerprint = ingest_fingerprint(&ingest, [landcover, natural_earth])?;
    if fs::read(&stamp).is_ok_and(|s| s == fingerprint.as_bytes()) {
        eprintln!("ingest skipped: {} is current", ingest.store.display());
        return Ok(None);
    }
    if let Err(e) = fs::remove_file(&stamp)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        return Err(io(&stamp, e));
    }
    let report = with_report(&ingest.store, |run| {
        if let Some(base) = landcover {
            kiln_ingest::fetch_landcover(base, &ingest.landcover, run)?;
        }
        if let Some(base) = natural_earth {
            kiln_ingest::fetch_natural_earth(base, &ingest.natural_earth, run)?;
        }
        Ok(kiln_ingest::run(&ingest, run)?)
    })?;
    fs::write(&stamp, fingerprint.as_bytes()).map_err(|e| io(&stamp, e))?;
    Ok(Some(report))
}

fn io(path: &Path, source: std::io::Error) -> Error {
    Error::Io {
        path: path.to_owned(),
        source,
    }
}

// `sources`: the land cover's and Natural Earth's base URLs, each while the settings read it.
fn ingest_fingerprint(opts: &IngestOptions, sources: [Option<&str>; 2]) -> Result<blake3::Hash> {
    let source = match &opts.source {
        Source::Url(url) => url.clone(),
        Source::Dir(dir) => fs::canonicalize(dir)
            .map_err(|e| io(dir, e))?
            .display()
            .to_string(),
    };
    let settings = opts.settings.canonical();
    let mut h = blake3::Hasher::new();
    let bbox = format!("{:?}", opts.bbox);
    let parts = [
        &kiln_store::FORMAT.to_le_bytes()[..],
        settings.as_bytes(),
        source.as_bytes(),
        bbox.as_bytes(),
    ];
    for part in parts
        .into_iter()
        .chain(sources.into_iter().flatten().map(str::as_bytes))
    {
        h.update(&(part.len() as u64).to_le_bytes());
        h.update(part);
    }
    Ok(h.finalize())
}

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

    #[test]
    fn basemap_examples_pass() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/profiles/basemap.toml");
        let keys = keys_of(&IngestSettings::load(None).unwrap());
        Profile::load_with(&path, &Registry::builtin(), &keys).unwrap_or_else(|e| panic!("{e}"));
    }
}
