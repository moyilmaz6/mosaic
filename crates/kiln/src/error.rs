use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum Error {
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
    #[error("{path}: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("building the thread pool: {0}")]
    Pool(#[from] rayon::ThreadPoolBuildError),
    #[error(transparent)]
    Settings(#[from] kiln_settings::SettingsError),
    #[error(transparent)]
    Profile(#[from] kiln_profile::ProfileError),
    #[error(transparent)]
    Expr(#[from] kiln_expr::ExprError),
    #[error(transparent)]
    Bind(#[from] kiln_bake::BindError),
    #[error(transparent)]
    Bake(#[from] kiln_bake::BakeError),
    #[error(transparent)]
    Ingest(#[from] kiln_ingest::IngestError),
    #[error(transparent)]
    Store(#[from] kiln_store::StoreError),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
