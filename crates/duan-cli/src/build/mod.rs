//! Build planning facade for generated runner projects.

pub mod cache;
mod runner_project;

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

use duan::scenario::Manifest;
use runner_project::{
    write_runner_project, CrateDependency, PackageInstall, RegistryConfig, RunnerProject,
};

pub type BuildResult<T> = std::result::Result<T, BuildError>;

pub use cache::cache_key;

pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

#[derive(Debug)]
pub enum BuildError {
    InvalidRunnerProject(String),
    WriteRunnerFile {
        path: PathBuf,
        source: io::Error,
    },
    RemoveRunnerLock {
        path: PathBuf,
        source: io::Error,
    },
    MissingRunnerManifest {
        runner_dir: PathBuf,
        manifest_path: PathBuf,
    },
    BuildRunnerStart {
        runner_dir: PathBuf,
        source: io::Error,
    },
    BuildRunnerFailed {
        runner_dir: PathBuf,
        status: ExitStatus,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BuildPlan {
    runner_crate_name: String,
    version: String,
    registry: Option<BuildRegistry>,
    scenario_path: PathBuf,
    package_dependencies: Vec<PackageDependency>,
    dependency_paths: BTreeMap<String, PathBuf>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BuildRegistry {
    name: String,
    index: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PackageDependency {
    crate_name: String,
    version: Option<String>,
    registry: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GeneratedRunner {
    output_dir: PathBuf,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BuildProfile {
    Debug,
    Release,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RunnerBuildPlan {
    runner_dir: PathBuf,
    manifest_path: PathBuf,
    profile: BuildProfile,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BuildRunnerCommand {
    plan: RunnerBuildPlan,
    cargo_bin: OsString,
    run_scenario: Option<PathBuf>,
}

impl BuildPlan {
    pub fn from_manifest(
        manifest: &Manifest,
        scenario_path: impl Into<PathBuf>,
        registry: Option<BuildRegistry>,
        resolved_versions: &BTreeMap<String, String>,
    ) -> Self {
        let package_dependencies = manifest
            .packages
            .iter()
            .map(|package| {
                PackageDependency::with_version(
                    crate_name_from_package_id(&package.id),
                    resolved_versions.get(&package.id).cloned(),
                )
                .with_registry(package.registry.clone())
            })
            .collect();

        Self {
            runner_crate_name: runner_name_from_scenario(&manifest.scenario.id),
            version: env!("CARGO_PKG_VERSION").to_string(),
            registry,
            scenario_path: scenario_path.into(),
            package_dependencies,
            dependency_paths: BTreeMap::new(),
        }
    }

    pub fn with_dependency_paths(mut self, dependency_paths: BTreeMap<String, PathBuf>) -> Self {
        self.dependency_paths = dependency_paths;
        self
    }

    pub fn runner_crate_name(&self) -> &str {
        &self.runner_crate_name
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn registry(&self) -> Option<&BuildRegistry> {
        self.registry.as_ref()
    }

    pub fn scenario_path(&self) -> &Path {
        &self.scenario_path
    }

    pub fn package_dependencies(&self) -> &[PackageDependency] {
        &self.package_dependencies
    }

    fn to_runner_project(&self) -> BuildResult<RunnerProject> {
        let mut dependencies = vec![self.duan_dependency()?];
        let mut installs = Vec::new();

        for package in &self.package_dependencies {
            dependencies.push(self.package_dependency(package)?);
            installs.push(PackageInstall::new(package.crate_name.clone()));
        }

        Ok(RunnerProject {
            name: self.runner_crate_name.clone(),
            version: self.version.clone(),
            registry: self.registry.as_ref().map(|registry| RegistryConfig {
                name: registry.name.clone(),
                index: registry.index.clone(),
            }),
            scenario_path: self.scenario_path.display().to_string(),
            dependencies,
            installs,
        })
    }

    fn duan_dependency(&self) -> BuildResult<CrateDependency> {
        if let Some(dependency) = self.path_dependency("duan") {
            return Ok(dependency
                .with_features(&["execution"])
                .without_default_features());
        }
        let dependency = match self.registry.as_ref() {
            Some(registry) => CrateDependency::registry("duan", &self.version, registry.name()),
            None => CrateDependency::crates_io("duan", &self.version),
        };
        Ok(dependency
            .with_features(&["execution"])
            .without_default_features())
    }

    fn package_dependency(&self, package: &PackageDependency) -> BuildResult<CrateDependency> {
        if let Some(dependency) = self.path_dependency(package.crate_name()) {
            return Ok(dependency);
        }

        let Some(version) = package.version.clone() else {
            return Err(BuildError::InvalidRunnerProject(format!(
                "dependency `{}` must have version or path override",
                package.crate_name()
            )));
        };

        match &package.registry {
            Some(registry) => Ok(CrateDependency::registry(
                package.crate_name.clone(),
                version,
                registry,
            )),
            None => Ok(CrateDependency::crates_io(
                package.crate_name.clone(),
                version,
            )),
        }
    }

    fn path_dependency(&self, crate_name: &str) -> Option<CrateDependency> {
        self.dependency_paths
            .get(crate_name)
            .map(|path| CrateDependency::path(crate_name, cargo_path(path)))
    }
}

fn cargo_path(path: &Path) -> String {
    path.display().to_string().replace('\\', "/")
}

impl BuildProfile {
    pub fn from_release_flag(release: bool) -> Self {
        if release {
            Self::Release
        } else {
            Self::Debug
        }
    }
}

impl RunnerBuildPlan {
    pub fn new(runner_dir: impl AsRef<Path>, profile: BuildProfile) -> BuildResult<Self> {
        let runner_dir = runner_dir.as_ref().to_path_buf();
        let manifest_path = runner_dir.join("Cargo.toml");

        if !manifest_path.is_file() {
            return Err(BuildError::MissingRunnerManifest {
                runner_dir,
                manifest_path,
            });
        }

        Ok(Self {
            runner_dir,
            manifest_path,
            profile,
        })
    }

    pub fn runner_dir(&self) -> &Path {
        &self.runner_dir
    }

    pub fn manifest_path(&self) -> &Path {
        &self.manifest_path
    }

    pub fn profile(&self) -> BuildProfile {
        self.profile
    }

    pub fn cargo_args(&self) -> Vec<OsString> {
        let mut args = vec![
            OsString::from("build"),
            OsString::from("--manifest-path"),
            self.manifest_path.as_os_str().to_owned(),
        ];

        if self.profile == BuildProfile::Release {
            args.push(OsString::from("--release"));
        }
        if self.has_lockfile() {
            args.push(OsString::from("--locked"));
        }

        args
    }

    pub fn cargo_run_args(&self, scenario: &Path) -> Vec<OsString> {
        let mut args = vec![
            OsString::from("run"),
            OsString::from("--manifest-path"),
            self.manifest_path.as_os_str().to_owned(),
        ];

        if self.profile == BuildProfile::Release {
            args.push(OsString::from("--release"));
        }
        if self.has_lockfile() {
            args.push(OsString::from("--locked"));
        }

        args.push(OsString::from("--"));
        args.push(scenario.as_os_str().to_owned());
        args
    }

    fn has_lockfile(&self) -> bool {
        self.runner_dir.join("Cargo.lock").is_file()
    }
}

impl BuildRunnerCommand {
    pub fn new(plan: RunnerBuildPlan) -> Self {
        Self {
            plan,
            cargo_bin: OsString::from("cargo"),
            run_scenario: None,
        }
    }

    pub fn with_cargo_bin(mut self, cargo_bin: impl Into<OsString>) -> Self {
        self.cargo_bin = cargo_bin.into();
        self
    }

    pub fn plan(&self) -> &RunnerBuildPlan {
        &self.plan
    }

    pub fn run_scenario(mut self, scenario: impl Into<PathBuf>) -> Self {
        self.run_scenario = Some(scenario.into());
        self
    }

    pub fn run(&self) -> BuildResult<()> {
        let args = if let Some(scenario) = &self.run_scenario {
            self.plan.cargo_run_args(scenario)
        } else {
            self.plan.cargo_args()
        };
        let status = Command::new(&self.cargo_bin)
            .args(args)
            .status()
            .map_err(|source| BuildError::BuildRunnerStart {
                runner_dir: self.plan.runner_dir.clone(),
                source,
            })?;

        if !status.success() {
            return Err(BuildError::BuildRunnerFailed {
                runner_dir: self.plan.runner_dir.clone(),
                status,
            });
        }

        Ok(())
    }
}

impl BuildRegistry {
    pub fn new(name: impl Into<String>, index: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            index: index.into(),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn index(&self) -> &str {
        &self.index
    }
}

impl PackageDependency {
    pub fn new(crate_name: impl Into<String>, version: impl Into<String>) -> Self {
        Self::with_version(crate_name, Some(version.into()))
    }

    pub fn with_version(crate_name: impl Into<String>, version: Option<String>) -> Self {
        Self {
            crate_name: crate_name.into(),
            version,
            registry: None,
        }
    }

    pub fn with_registry(mut self, registry: Option<String>) -> Self {
        self.registry = registry;
        self
    }

    pub fn crate_name(&self) -> &str {
        &self.crate_name
    }

    pub fn version(&self) -> Option<&str> {
        self.version.as_deref()
    }
}

impl GeneratedRunner {
    pub fn write(plan: &BuildPlan, output_dir: impl AsRef<Path>) -> BuildResult<Self> {
        write_runner_project(&plan.to_runner_project()?, output_dir.as_ref())?;

        Ok(Self {
            output_dir: output_dir.as_ref().to_path_buf(),
        })
    }

    pub fn output_dir(&self) -> &Path {
        &self.output_dir
    }
}

fn runner_name_from_scenario(id: &str) -> String {
    format!("{}-runner", to_kebab(id))
}

fn crate_name_from_package_id(id: &str) -> String {
    to_kebab(id)
}

fn to_kebab(value: &str) -> String {
    let mut output = String::new();
    let mut last_was_separator = false;

    for ch in value.chars() {
        if ch.is_ascii_alphanumeric() {
            output.push(ch.to_ascii_lowercase());
            last_was_separator = false;
        } else if !last_was_separator && !output.is_empty() {
            output.push('-');
            last_was_separator = true;
        }
    }

    output.trim_end_matches('-').to_string()
}

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRunnerProject(message) => {
                write!(f, "invalid runner project model: {message}")
            }
            Self::WriteRunnerFile { path, source } => write!(
                f,
                "failed to write generated runner file {}: {source}",
                path.display()
            ),
            Self::RemoveRunnerLock { path, source } => write!(
                f,
                "failed to remove stale runner lock {}: {source}",
                path.display()
            ),
            Self::MissingRunnerManifest {
                runner_dir,
                manifest_path,
            } => write!(
                f,
                "runner directory `{}` does not contain runner manifest `{}`",
                runner_dir.display(),
                manifest_path.display()
            ),
            Self::BuildRunnerStart { runner_dir, source } => write!(
                f,
                "failed to start cargo build for runner directory `{}`: {source}",
                runner_dir.display()
            ),
            Self::BuildRunnerFailed { runner_dir, status } => write!(
                f,
                "cargo build failed for runner directory `{}` with status {status}",
                runner_dir.display()
            ),
        }
    }
}

impl std::error::Error for BuildError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::WriteRunnerFile { source, .. } => Some(source),
            Self::RemoveRunnerLock { source, .. } => Some(source),
            Self::BuildRunnerStart { source, .. } => Some(source),
            Self::InvalidRunnerProject(_)
            | Self::MissingRunnerManifest { .. }
            | Self::BuildRunnerFailed { .. } => None,
        }
    }
}
