mod builder;
mod example;
mod gate;
mod names;
mod profile;
mod source;
mod typed;
mod zoom;

use std::path::PathBuf;

pub use builder::Builder;
pub use gate::Check;
pub use profile::{Keys, Labels, Layer, Models, PlacedModel, Profile, Raised, Relief, Table};
pub use source::{
    Attribute, ColumnType, ExampleSource, LabelGrid, LayerSource, Merge, ModelsSource,
    PlacedSource, ProfileSource, ReliefSource, Scalar, TransliterationSource, TransliterationTable,
    ZoomValue,
};
pub use zoom::{ClassSchema, ZoomSchema};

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
