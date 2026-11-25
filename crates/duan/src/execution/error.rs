use thiserror::Error;

pub type ExecResult<T> = std::result::Result<T, ExecError>;

#[derive(Debug, Error)]
pub enum ExecError {
    #[error(transparent)]
    Package(#[from] crate::packages::PackageError),

    #[error("failed to build runtime world: {0}")]
    BuildWorld(#[from] crate::runtime::WorldBuildError),

    #[error("invalid output path `{path}`: {detail}")]
    InvalidOutputPath { path: String, detail: String },

    #[error("failed to write output `{path}`: {source}")]
    OutputIo {
        path: std::path::PathBuf,
        source: std::io::Error,
    },

    #[error("failed to serialize output: {0}")]
    OutputJson(#[from] serde_json::Error),
}
