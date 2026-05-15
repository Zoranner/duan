//! Build planning facade for generated runner projects.

use std::fmt;
use std::path::{Path, PathBuf};

use duan_runner_generator::error::RunnerGeneratorError;
use duan_runner_generator::model::{
    CrateDependency, PackageInstall, RegistryConfig, RunnerProject,
};
use duan_runner_generator::writer::write_runner_project;
use duan_scenario::Manifest;

pub type BuildResult<T> = std::result::Result<T, BuildError>;

pub const CRATE_NAME: &str = env!("CARGO_PKG_NAME");

#[derive(Debug)]
pub enum BuildError {
    GenerateRunner(RunnerGeneratorError),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BuildPlan {
    runner_crate_name: String,
    version: String,
    registry: BuildRegistry,
    scenario_path: PathBuf,
    package_dependencies: Vec<PackageDependency>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BuildRegistry {
    name: String,
    index: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PackageDependency {
    crate_name: String,
    version: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GeneratedRunner {
    output_dir: PathBuf,
}

impl BuildPlan {
    pub fn from_manifest(
        manifest: &Manifest,
        scenario_path: impl Into<PathBuf>,
        registry: BuildRegistry,
    ) -> Self {
        let package_dependencies = manifest
            .packages
            .iter()
            .map(|package| {
                PackageDependency::new(
                    crate_name_from_package_id(&package.id),
                    package.version.clone(),
                )
            })
            .collect();

        Self {
            runner_crate_name: runner_name_from_scenario(&manifest.scenario.id),
            version: env!("CARGO_PKG_VERSION").to_string(),
            registry,
            scenario_path: scenario_path.into(),
            package_dependencies,
        }
    }

    pub fn runner_crate_name(&self) -> &str {
        &self.runner_crate_name
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn registry(&self) -> &BuildRegistry {
        &self.registry
    }

    pub fn scenario_path(&self) -> &Path {
        &self.scenario_path
    }

    pub fn package_dependencies(&self) -> &[PackageDependency] {
        &self.package_dependencies
    }

    fn to_runner_project(&self) -> RunnerProject {
        let mut dependencies = vec![
            CrateDependency::registry("duan", &self.version, self.registry.name()),
            CrateDependency::registry("duan-catalog", &self.version, self.registry.name()),
            CrateDependency::registry("duan-scenario", &self.version, self.registry.name()),
        ];
        let mut installs = Vec::new();

        for package in &self.package_dependencies {
            dependencies.push(CrateDependency::registry(
                package.crate_name.clone(),
                package.version.clone(),
                self.registry.name(),
            ));
            installs.push(PackageInstall::new(package.crate_name.clone()));
        }

        RunnerProject {
            name: self.runner_crate_name.clone(),
            version: self.version.clone(),
            registry: RegistryConfig {
                name: self.registry.name.clone(),
                index: self.registry.index.clone(),
            },
            scenario_path: self.scenario_path.display().to_string(),
            dependencies,
            installs,
        }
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
        Self {
            crate_name: crate_name.into(),
            version: version.into(),
        }
    }

    pub fn crate_name(&self) -> &str {
        &self.crate_name
    }

    pub fn version(&self) -> &str {
        &self.version
    }
}

impl GeneratedRunner {
    pub fn write(plan: &BuildPlan, output_dir: impl AsRef<Path>) -> BuildResult<Self> {
        write_runner_project(&plan.to_runner_project(), output_dir.as_ref())
            .map_err(BuildError::GenerateRunner)?;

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
            Self::GenerateRunner(source) => write!(f, "failed to generate runner: {source}"),
        }
    }
}

impl std::error::Error for BuildError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::GenerateRunner(source) => Some(source),
        }
    }
}
