#![allow(unused_variables, dead_code, clippy::ptr_arg)] // skeleton: remove with the last todo!()

use crate::{IngestSettings, Profile};

// Checks that need more than the TOML shape; the message names the key.
pub(crate) fn ingest(settings: &IngestSettings) -> Result<(), String> {
    todo!()
}

pub(crate) fn profile(profile: &Profile) -> Result<(), String> {
    todo!()
}
