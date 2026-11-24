mod same;

use std::fmt::Display;
use std::path::PathBuf;

use clap::{Args, Parser};

#[derive(Parser)]
#[command(
    name = "kiln-check",
    about = "Reference checks for Kiln stores and archives"
)]
enum Command {
    /// Byte compare two stores, or compare two archives tile by tile id (decoded by default)
    Same(SameArgs),
}

#[derive(Args)]
pub(crate) struct SameArgs {
    pub a: PathBuf,
    pub b: PathBuf,
    /// Archives: compare each tile's bytes instead of its decoded content
    #[arg(long)]
    pub payload: bool,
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
    }
}
