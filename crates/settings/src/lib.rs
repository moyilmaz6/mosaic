mod ingest;
mod job;
mod profile;
mod validate;

use std::path::{Path, PathBuf};

pub use ingest::{AttrKind, AttributeSpec, DatasetSettings, IngestSettings, Limits, StoreSettings};
pub use job::{Job, JobBake, JobIngest};
pub use profile::{
    AttrMatch, AttributeRule, ClassRule, LabelGrid, Layer, Profile, Scalar, ZoomBy, ZoomSteps,
};

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("cannot read {path}: {source}")]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("{origin}: {source}")]
    Parse {
        origin: String,
        source: toml::de::Error,
    },
    #[error("{origin}: {message}")]
    Invalid { origin: String, message: String },
}

// Reads `path`, or takes the embedded default when None; returns (origin, text).
fn read_text(
    path: Option<&Path>,
    default: &'static str,
) -> Result<(String, String), SettingsError> {
    match path {
        None => Ok(("<embedded default>".to_owned(), default.to_owned())),
        Some(path) => std::fs::read_to_string(path)
            .map(|text| (path.display().to_string(), text))
            .map_err(|source| SettingsError::Read {
                path: path.to_owned(),
                source,
            }),
    }
}

fn parse<T: serde::de::DeserializeOwned>(
    origin: &str,
    text: &str,
    validate: impl FnOnce(&T) -> Result<(), String>,
) -> Result<T, SettingsError> {
    let value: T = toml::from_str(text).map_err(|source| SettingsError::Parse {
        origin: origin.to_owned(),
        source,
    })?;
    validate(&value).map_err(|message| SettingsError::Invalid {
        origin: origin.to_owned(),
        message,
    })?;
    Ok(value)
}
