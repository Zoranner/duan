use thiserror::Error;

pub type ExecResult<T> = std::result::Result<T, ExecError>;

#[derive(Debug, Error)]
pub enum ExecError {
    #[error(transparent)]
    Package(#[from] duan_catalog::PackageError),

    #[error("failed to build runtime world: {0}")]
    BuildWorld(#[from] duan_runtime::WorldBuildError),
}
