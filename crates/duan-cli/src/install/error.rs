use std::path::PathBuf;

use thiserror::Error;

use duan::scenario::LockError;

#[derive(Debug, Error)]
pub enum InstallError {
    #[error("failed to access `{path}`: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("failed to parse cargo config `{path}`: {source}")]
    ParseConfig {
        path: PathBuf,
        #[source]
        source: Box<toml::de::Error>,
    },

    #[error("failed to start cargo in `{dir}`: {source}")]
    CargoStart {
        dir: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("cargo failed in `{dir}` with {status}: {stderr}")]
    CargoFailed {
        dir: PathBuf,
        status: std::process::ExitStatus,
        stderr: String,
    },

    #[error("failed to parse resolved Cargo.lock: {source}")]
    ParseCargoLock {
        #[source]
        source: Box<toml::de::Error>,
    },

    #[error("package `{package}` was not resolved by cargo")]
    Unresolved { package: String },

    #[error("package `{package}` resolved more than once")]
    AmbiguousResolution { package: String },

    #[error("package `{package}` resolved to {actual}, which does not satisfy {requirement}")]
    VersionMismatch {
        package: String,
        actual: String,
        requirement: String,
    },

    #[error("package `{package}` checksum changed: lock has {locked}, registry has {resolved}")]
    ChecksumMismatch {
        package: String,
        locked: String,
        resolved: String,
    },

    #[error("package `{package}` locked at {locked}, registry resolved {resolved}")]
    LockedVersionChanged {
        package: String,
        locked: String,
        resolved: String,
    },

    #[error("package `{package}` source changed from {locked} to {resolved}")]
    SourceChanged {
        package: String,
        locked: String,
        resolved: String,
    },

    #[error("package `{package}` has invalid version requirement `{requirement}`: {source}")]
    InvalidRequirement {
        package: String,
        requirement: String,
        #[source]
        source: semver::Error,
    },

    #[error(
        "scenario lock `{}` is missing; run `duan install` without `--locked` first",
        path.display()
    )]
    MissingLock { path: PathBuf },

    #[error("package `{package}` is missing from the scenario lock")]
    MissingLockedPackage { package: String },

    #[error("package `{package}` has no version requirement; add one or use a path package")]
    MissingVersion { package: String },

    #[error(
        "registry `{registry}` has no index; add it to the scenario .cargo/config.toml or pass --registry {registry}=<index>"
    )]
    MissingRegistryIndex { registry: String },

    #[error(transparent)]
    Lock(#[from] LockError),
}
