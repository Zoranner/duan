use std::io;
use std::path::PathBuf;

use thiserror::Error;

pub type Result<T> = std::result::Result<T, CliError>;

#[derive(Debug, Error)]
pub enum CliError {
    #[error("failed to load scenario `{}`: {source}", path.display())]
    LoadScenario {
        path: PathBuf,
        source: duan::scenario::ManifestError,
    },

    #[error("scenario lock error: {0}")]
    ScenarioLock(#[from] duan::scenario::LockError),

    #[error("invalid registry option `{value}`; expected NAME=INDEX")]
    InvalidRegistryOption { value: String },

    #[error("scenario lock `{}` is missing; run `duan install` first", path.display())]
    MissingInstallLock { path: PathBuf },

    #[error("package `{package}` has no locked version; run `duan install` first")]
    MissingLockedVersion { package: String },

    #[error("runner generation supports one registry; the scenario lock lists more than one")]
    MultipleRegistries,

    #[error("failed to install packages for scenario `{}`: {source}", scenario.display())]
    InstallScenario {
        scenario: PathBuf,
        source: Box<crate::install::InstallError>,
    },

    #[error(
        "failed to generate runner for scenario `{}` into `{}`: {source}",
        scenario.display(),
        output_dir.display()
    )]
    GenerateRunner {
        scenario: PathBuf,
        output_dir: PathBuf,
        source: Box<crate::build::BuildError>,
    },

    #[error("failed to inspect package path `{}`: {source}", path.display())]
    ReadPackage {
        path: PathBuf,
        source: Box<duan::packages::PackageError>,
    },

    #[error(
        "failed to resolve package path `{}` for scenario `{}`: {source}",
        path.display(),
        scenario.display()
    )]
    ResolveScenarioPackagePath {
        scenario: PathBuf,
        path: PathBuf,
        source: io::Error,
    },

    #[error("failed to build runner in directory `{}`: {source}", runner_dir.display())]
    BuildRunner {
        runner_dir: PathBuf,
        source: Box<crate::build::BuildError>,
    },

    #[error("failed to write build cache key `{path}`: {source}")]
    CacheKey { path: PathBuf, source: io::Error },

    #[error(
        "failed to run generated runner in directory `{}` for scenario `{}`: {source}",
        runner_dir.display(),
        scenario.display()
    )]
    RunRunner {
        runner_dir: PathBuf,
        scenario: PathBuf,
        source: Box<crate::build::BuildError>,
    },

    #[error(
        "invalid delivery path for scenario `{}`, runner `{}`, out dir `{}`: {detail}",
        scenario.display(),
        runner.display(),
        out_dir.display()
    )]
    InvalidDeliveryPath {
        scenario: PathBuf,
        runner: PathBuf,
        out_dir: PathBuf,
        detail: &'static str,
    },

    #[error(
        "failed to deliver scenario `{}` with runner `{}` into out dir `{}`: {source}",
        scenario.display(),
        runner.display(),
        out_dir.display()
    )]
    DeliverRunner {
        scenario: PathBuf,
        runner: PathBuf,
        out_dir: PathBuf,
        source: io::Error,
    },

    #[error("scenario lock `{}` is missing; run generate first", path.display())]
    MissingScenarioLock { path: PathBuf },

    #[error(
        "failed to copy delivery asset `{}` into `{}`: {source}",
        path.display(),
        out_dir.display()
    )]
    DeliverAsset {
        path: PathBuf,
        out_dir: PathBuf,
        source: io::Error,
    },
}
