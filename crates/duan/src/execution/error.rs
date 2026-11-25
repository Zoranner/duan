use thiserror::Error;

pub type ExecResult<T> = std::result::Result<T, ExecError>;

#[derive(Debug, Error)]
pub enum ExecError {
    #[error(transparent)]
    Package(#[from] crate::packages::PackageError),

    #[error("failed to build runtime world: {0}")]
    BuildWorld(#[from] crate::runtime::WorldBuildError),
}
