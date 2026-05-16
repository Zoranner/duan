use thiserror::Error;

pub type RunnerResult<T> = std::result::Result<T, RunnerError>;

#[derive(Debug, Error)]
pub enum RunnerError {
    #[error(transparent)]
    Package(#[from] duan_catalog::PackageError),

    #[error("failed to build runtime world: {0}")]
    BuildWorld(#[from] duan_runtime::WorldBuildError),
}
