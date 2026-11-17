use std::path::{Path, PathBuf};

use anyhow::Context;
use clap::builder::{PossibleValuesParser, TypedValueParser};
use clap::{Args, Parser, Subcommand};
use kiln_bake::BakeOptions;
use kiln_core::report::Run;
use kiln_core::{Bbox, Resources, ZoomRange};
use kiln_ingest::{IngestOptions, Pass, Source};
use kiln_store::CutOptions;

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
    /// Ingest an Overture release into a store
    Ingest(IngestArgs),
    /// Cut a smaller store out of a planet store
    Cut(CutArgs),
    /// Bake a store into a PMTiles archive
    Bake(BakeArgs),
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
struct IngestArgs {
    /// Local hive directory (theme=*/type=*/*.parquet) or release base URL
    #[arg(long)]
    source: Source,
    #[arg(long)]
    store: PathBuf,
    /// minlon,minlat,maxlon,maxlat; the whole source when omitted
    #[arg(long)]
    bbox: Option<Bbox>,
    /// Ingest settings TOML; the embedded default when omitted
    #[arg(long)]
    settings: Option<PathBuf>,
    /// Start at this pass, reusing the work files of the earlier ones
    #[arg(long, value_parser = pass_parser())]
    from_pass: Option<Pass>,
    #[command(flatten)]
    resources: ResourceArgs,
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

#[derive(Args)]
struct BakeArgs {
    #[arg(long)]
    store: PathBuf,
    /// The archive to write; an existing one there is the cache
    #[arg(long)]
    out: PathBuf,
    /// Profile TOML; the embedded default when omitted
    #[arg(long)]
    profile: Option<PathBuf>,
    /// Inclusive zoom range A..B
    #[arg(long)]
    zooms: Option<ZoomRange>,
    /// minlon,minlat,maxlon,maxlat
    #[arg(long)]
    bbox: Option<Bbox>,
    /// Ignore the existing archive and its key file
    #[arg(long)]
    cold: bool,
    /// Re-bake whenever the profile changes
    #[arg(long)]
    watch: bool,
    #[command(flatten)]
    resources: ResourceArgs,
}

#[derive(Args)]
struct ResourceArgs {
    /// Worker threads; all cores when omitted
    #[arg(long, value_parser = clap::value_parser!(u32).range(1..))]
    threads: Option<u32>,
    /// Memory budget in MB
    #[arg(long, value_parser = clap::value_parser!(u64).range(1..))]
    memory_mb: Option<u64>,
    /// Directory for temporary work files
    #[arg(long)]
    work_dir: Option<PathBuf>,
}

impl From<ResourceArgs> for Resources {
    fn from(a: ResourceArgs) -> Resources {
        Resources {
            threads: a.threads.map(|t| t as usize),
            memory_mb: a.memory_mb,
            work_dir: a.work_dir,
        }
    }
}

fn pass_parser() -> impl TypedValueParser<Value = Pass> {
    PossibleValuesParser::new(Pass::ALL.map(Pass::name))
        .map(|s| s.parse::<Pass>().expect("a listed pass name parses"))
}

fn main() -> anyhow::Result<()> {
    match Cli::parse().command {
        Command::Ingest(a) => {
            let opts = IngestOptions {
                source: a.source,
                store: a.store,
                bbox: a.bbox,
                settings: a.settings,
                from_pass: a.from_pass,
                resources: a.resources.into(),
            };
            with_report(&opts.store, |run| Ok(kiln_ingest::run(&opts, run)?))
        }
        Command::Cut(a) => {
            let opts = CutOptions {
                store: a.store,
                bbox: a.bbox,
                out: a.out,
            };
            with_report(&opts.out, |run| Ok(kiln_store::cut(&opts, run)?))
        }
        Command::Bake(a) => {
            let opts = BakeOptions {
                store: a.store,
                out: a.out,
                profile: a.profile,
                zooms: a.zooms,
                bbox: a.bbox,
                cold: a.cold,
                watch: a.watch,
                resources: a.resources.into(),
            };
            with_report(&opts.out, |run| Ok(kiln_bake::run(&opts, run)?))
        }
        Command::Release {
            command: ReleaseCommand::Latest,
        } => {
            let release = kiln_ingest::latest_release()?;
            println!("{}\t{}", release.id, release.base_url);
            Ok(())
        }
    }
}

// Runs one command and writes its report to `<target>.report.json`.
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
