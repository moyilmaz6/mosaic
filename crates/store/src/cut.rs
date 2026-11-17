#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use std::path::PathBuf;

use kiln_core::Bbox;
use kiln_core::report::Run;

use crate::Result;

#[derive(Clone, Debug, PartialEq)]
pub struct CutOptions {
    pub store: PathBuf,
    pub bbox: Bbox,
    pub out: PathBuf,
}

// Cells in bbox, their low-level ancestors and every row they reference; class codes unchanged.
pub fn cut(opts: &CutOptions, run: &mut Run) -> Result<()> {
    todo!()
}
