mod decode;
mod exact;
mod same;
mod union;

use std::fmt::Display;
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
    /// Ingest settings TOML the store was ingested with; the embedded default when omitted
    #[arg(long)]
    pub settings: Option<PathBuf>,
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
    /// Directory that receives one file per mismatching group
    #[arg(long, default_value = "union-corpus")]
    pub corpus: PathBuf,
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

const SHOWN: usize = 50;

// Mismatches are printed as they are found, up to SHOWN; the rest are only counted.
#[derive(Default)]
pub(crate) struct Findings {
    total: usize,
}

impl Findings {
    pub fn add(&mut self, message: impl Display) {
        if self.total < SHOWN {
            println!("MISMATCH {message}");
        } else if self.total == SHOWN {
            println!("... further mismatches are counted, not shown");
        }
        self.total += 1;
    }

    pub fn finish(self, check: &str) -> anyhow::Result<()> {
        if self.total > 0 {
            anyhow::bail!("{check}: {} mismatches", self.total);
        }
        println!("{check}: no mismatch");
        Ok(())
    }
}

pub(crate) fn tile_name(node: kiln_core::Node) -> String {
    format!("tile z{}/{}/{}", node.z, node.x, node.y)
}

fn main() -> anyhow::Result<()> {
    match Command::parse() {
        Command::Same(a) => same::run(&a),
        Command::Exact(a) => exact::run(&a),
        Command::Union(a) => union::run(&a),
        Command::Decode(a) => decode::run(&a),
    }
}
