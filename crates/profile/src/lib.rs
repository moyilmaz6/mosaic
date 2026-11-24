mod profile;
mod source;

use std::path::PathBuf;

pub use profile::{Layer, Profile, Sort, Table};
pub use source::{LabelGrid, LayerSource, Scalar, Source, ZoomValue};

#[derive(Debug, thiserror::Error)]
pub enum ProfileError {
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
