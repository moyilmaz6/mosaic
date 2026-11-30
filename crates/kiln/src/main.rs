use std::path::PathBuf;

use anyhow::Context;
use clap::{Args, Parser, Subcommand};
use kiln::Job;
use kiln_core::Bbox;

#[derive(Parser)]
#[command(
    name = "kiln",
    version,
    about = "Bakes Overture releases into PMTiles of Tessera tiles"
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
    kiln_core::remove_on_panic();
    match Cli::parse().command {
        Command::Run { job } => {
            kiln::run(&Job::load(&job)?)?;
        }
        Command::Explain { job } => print!("{}", kiln::explain(&Job::load(&job)?)?),
        Command::Cut(_) => anyhow::bail!("kiln cut is not built yet on the new store"),
        Command::Release {
            command: ReleaseCommand::Latest,
        } => {
            let release = kiln::latest_release().context("fetching the latest release")?;
            println!("{}\t{}", release.id, release.base_url);
        }
    }
    Ok(())
}
