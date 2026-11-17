mod decode;
mod exact;
mod same;
mod union;

use std::path::PathBuf;

use clap::{Args, Parser};
use kiln_core::ZoomRange;
use kiln_ingest::Source;

#[allow(dead_code)] // skeleton: the checks pass it to Run::new
mod build {
    include!(concat!(env!("OUT_DIR"), "/build_id.rs"));
}

#[derive(Parser)]
#[command(
    name = "kiln-check",
    about = "Reference checks for Kiln stores and archives"
)]
enum Command {
    /// Byte compare two stores or two archives
    Same(SameArgs),
    /// Units from the store against whole-feature references
    Exact(ExactArgs),
    /// Our union against i_overlay on the same groups
    Union(UnionArgs),
    /// Every tile decoded against its pre-encode columns
    Decode(DecodeArgs),
}

#[derive(Args)]
pub(crate) struct SameArgs {
    pub a: PathBuf,
    pub b: PathBuf,
}

#[derive(Args)]
pub(crate) struct ExactArgs {
    #[arg(long)]
    pub store: PathBuf,
    /// The Overture source the store was ingested from
    #[arg(long)]
    pub source: Source,
    /// Profile TOML; the embedded default when omitted
    #[arg(long)]
    pub profile: Option<PathBuf>,
    #[arg(long)]
    pub zooms: Option<ZoomRange>,
    /// Layer names; all layers when omitted
    #[arg(long, num_args = 1.., value_delimiter = ',')]
    pub layers: Vec<String>,
}

#[derive(Args)]
pub(crate) struct UnionArgs {
    #[arg(long)]
    pub store: PathBuf,
    /// Profile TOML; the embedded default when omitted
    #[arg(long)]
    pub profile: Option<PathBuf>,
    #[arg(long, num_args = 1.., value_delimiter = ',')]
    pub layers: Vec<String>,
    #[arg(long)]
    pub zooms: Option<ZoomRange>,
}

#[derive(Args)]
pub(crate) struct DecodeArgs {
    #[arg(long)]
    pub archive: PathBuf,
    #[arg(long)]
    pub store: PathBuf,
    /// Profile TOML; the embedded default when omitted
    #[arg(long)]
    pub profile: Option<PathBuf>,
}

fn main() -> anyhow::Result<()> {
    match Command::parse() {
        Command::Same(a) => same::run(&a),
        Command::Exact(a) => exact::run(&a),
        Command::Union(a) => union::run(&a),
        Command::Decode(a) => decode::run(&a),
    }
}
