use std::fs;
use std::path::{Path, PathBuf};

use anyhow::Context;
use clap::{Args, Parser, Subcommand};
use kiln_bake::BakeOptions;
use kiln_core::report::Run;
use kiln_core::{Bbox, Resources};
use kiln_expr::Registry;
use kiln_ingest::{IngestOptions, Source};
use kiln_profile::Profile;
use kiln_settings::{IngestSettings, Job};
use kiln_store::Store;

include!(concat!(env!("OUT_DIR"), "/build_id.rs"));

#[derive(Parser)]
#[command(
    name = "kiln",
    version,
    about = "Bakes Overture releases into PMTiles of MLT tiles"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Run a job file: ingest the source into the store when it has [ingest], then bake the store into an archive
    Run {
        /// The job TOML
        job: PathBuf,
    },
    /// Print what a job's profile does to its store: per layer and zoom, the classes kept, the residual expressions and the output columns
    Explain {
        /// The job TOML
        job: PathBuf,
    },
    /// Cut a smaller store out of a planet store
    Cut(CutArgs),
    /// Overture releases
    Release {
        #[command(subcommand)]
        command: ReleaseCommand,
    },
}

#[derive(Subcommand)]
enum ReleaseCommand {
    /// Print the latest release id and base URL
    Latest,
}

#[derive(Args)]
struct CutArgs {
    /// The planet store to cut from
    #[arg(long)]
    store: PathBuf,
    /// minlon,minlat,maxlon,maxlat
    #[arg(long)]
    bbox: Bbox,
    #[arg(long)]
    out: PathBuf,
}

fn main() -> anyhow::Result<()> {
    match Cli::parse().command {
        Command::Run { job } => run(&job),
        Command::Explain { job } => explain(&job),
        Command::Cut(_) => anyhow::bail!("kiln cut is not built yet on the new store"),
        Command::Release {
            command: ReleaseCommand::Latest,
        } => {
            let release = kiln_ingest::latest_release()?;
            println!("{}\t{}", release.id, release.base_url);
            Ok(())
        }
    }
}

fn explain(path: &Path) -> anyhow::Result<()> {
    let job = Job::load(path)?;
    let registry = Registry::builtin();
    let profile = Profile::load_with(job.bake.profile.as_deref(), &registry)?;
    let store =
        Store::open(&job.store).with_context(|| format!("opening {}", job.store.display()))?;
    let bound = kiln_bake::bind(&profile, &store, &registry)?;
    print!("{}", bound.explain());
    Ok(())
}

fn run(path: &Path) -> anyhow::Result<()> {
    let job = Job::load(path)?;
    let registry = Registry::builtin();
    let profile = Profile::load_with(job.bake.profile.as_deref(), &registry)?;
    threads(&job.resources)?;
    if let Some(ingest) = &job.ingest {
        let source = if ingest.is_latest() {
            Source::Url(kiln_ingest::latest_release()?.base_url)
        } else {
            ingest.source.parse()?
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
        let fingerprint = ingest_fingerprint(&ingest)?;
        if fs::read(&stamp).is_ok_and(|s| s == fingerprint.as_bytes()) {
            eprintln!("ingest skipped: {} is current", ingest.store.display());
        } else {
            if let Err(e) = fs::remove_file(&stamp)
                && e.kind() != std::io::ErrorKind::NotFound
            {
                return Err(e).with_context(|| format!("removing {}", stamp.display()));
            }
            with_report(&ingest.store, |run| Ok(kiln_ingest::run(&ingest, run)?))?;
            fs::write(&stamp, fingerprint.as_bytes())
                .with_context(|| format!("writing {}", stamp.display()))?;
        }
    }
    let bake = BakeOptions {
        store: job.store,
        out: job.bake.out,
        zooms: job.bake.zooms,
        bbox: job.bake.bbox,
        resources: job.resources,
    };
    with_report(&bake.out, |run| {
        Ok(kiln_bake::bake(&bake, &profile, &registry, run)?)
    })
}

// In the store directory; a dot name, so rewriting the store leaves it to us.
const STAMP: &str = ".kiln-ingest";

// Everything that decides the store's bytes: store format, store-crate code, parsed settings, source and bbox.
fn ingest_fingerprint(opts: &IngestOptions) -> anyhow::Result<blake3::Hash> {
    // Local directory sources are assumed immutable: identified by canonical path, not content.
    let source = match &opts.source {
        Source::Url(url) => url.clone(),
        Source::Dir(dir) => fs::canonicalize(dir)
            .with_context(|| format!("reading {}", dir.display()))?
            .display()
            .to_string(),
    };
    let settings = IngestSettings::load(opts.settings.as_deref())?.canonical();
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

// Runs one command and writes its report to `<target>.report.json`.
// The process-wide rayon pool every stage's parallel work runs on.
fn threads(r: &Resources) -> anyhow::Result<()> {
    rayon::ThreadPoolBuilder::new()
        .num_threads(r.threads())
        .build_global()
        .context("building the thread pool")
}

fn with_report(
    target: &Path,
    f: impl FnOnce(&mut Run) -> anyhow::Result<()>,
) -> anyhow::Result<()> {
    let command = std::env::args().collect::<Vec<_>>().join(" ");
    let mut run = Run::new(&command, BUILD_ID);
    f(&mut run)?;
    let mut path = target.components().as_path().as_os_str().to_owned();
    path.push(".report.json");
    let path = PathBuf::from(path);
    run.finish(&path)
        .with_context(|| format!("writing {}", path.display()))?;
    Ok(())
}
