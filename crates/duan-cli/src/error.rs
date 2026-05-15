use std::io;
use std::path::PathBuf;

use thiserror::Error;

pub type Result<T> = std::result::Result<T, CliError>;

#[derive(Debug, Error)]
pub enum CliError {
    #[error("failed to load scenario `{}`: {source}", path.display())]
    LoadScenario {
        path: PathBuf,
        source: duan_scenario::ManifestError,
    },

    #[error(
        "failed to generate runner for scenario `{}` into `{}`: {source}",
        scenario.display(),
        output_dir.display()
    )]
    GenerateRunner {
        scenario: PathBuf,
        output_dir: PathBuf,
        source: Box<duan_build::BuildError>,
    },

    #[error("failed to inspect package path `{}`: {source}", path.display())]
    ReadPackage {
        path: PathBuf,
        source: Box<duan_catalog::PackageError>,
    },

    #[error("failed to build runner in directory `{}`: {source}", runner_dir.display())]
    BuildRunner {
        runner_dir: PathBuf,
        source: Box<duan_build::BuildError>,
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

    #[error("not implemented: {command}")]
    NotImplemented { command: &'static str },
}

impl CliError {
    pub fn not_implemented(command: &'static str) -> Self {
        Self::NotImplemented { command }
    }
}
