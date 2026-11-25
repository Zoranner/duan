use std::fs;
use std::path::{Path, PathBuf};

use crate::build::{BuildError, BuildResult};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RunnerProject {
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) registry: Option<RegistryConfig>,
    pub(crate) scenario_path: String,
    pub(crate) dependencies: Vec<CrateDependency>,
    pub(crate) installs: Vec<PackageInstall>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RegistryConfig {
    pub(crate) name: String,
    pub(crate) index: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct CrateDependency {
    pub(crate) name: String,
    pub(crate) source: CrateDependencySource,
    pub(crate) features: Vec<String>,
    pub(crate) default_features: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum CrateDependencySource {
    Registry {
        version: String,
        registry: Option<String>,
    },
    Path {
        path: String,
    },
}

impl CrateDependency {
    pub(crate) fn registry(
        name: impl Into<String>,
        version: impl Into<String>,
        registry: impl Into<String>,
    ) -> Self {
        Self {
            name: name.into(),
            source: CrateDependencySource::Registry {
                version: version.into(),
                registry: Some(registry.into()),
            },
            features: Vec::new(),
            default_features: true,
        }
    }

    pub(crate) fn crates_io(name: impl Into<String>, version: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            source: CrateDependencySource::Registry {
                version: version.into(),
                registry: None,
            },
            features: Vec::new(),
            default_features: true,
        }
    }

    pub(crate) fn path(name: impl Into<String>, path: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            source: CrateDependencySource::Path { path: path.into() },
            features: Vec::new(),
            default_features: true,
        }
    }

    pub(crate) fn with_features(mut self, features: &[&str]) -> Self {
        self.features = features
            .iter()
            .map(|feature| (*feature).to_owned())
            .collect();
        self
    }

    pub(crate) fn without_default_features(mut self) -> Self {
        self.default_features = false;
        self
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PackageInstall {
    pub(crate) crate_name: String,
}

impl PackageInstall {
    pub(crate) fn new(crate_name: impl Into<String>) -> Self {
        Self {
            crate_name: crate_name.into(),
        }
    }
}

pub(crate) fn write_runner_project(
    project: &RunnerProject,
    output_dir: impl AsRef<Path>,
) -> BuildResult<()> {
    validate_project(project)?;

    let output_dir = output_dir.as_ref();
    let project = relativize_project(project, output_dir);
    remove_stale_lock(output_dir)?;
    write_file(
        output_dir.join("Cargo.toml"),
        render_cargo_toml(&project).into_bytes(),
    )?;
    if let Some(registry) = &project.registry {
        write_file(
            output_dir.join(".cargo").join("config.toml"),
            render_cargo_config(registry).into_bytes(),
        )?;
    }
    write_file(
        output_dir.join("src").join("main.rs"),
        render_main_rs(&project).into_bytes(),
    )?;

    Ok(())
}

fn remove_stale_lock(output_dir: &Path) -> BuildResult<()> {
    let path = output_dir.join("Cargo.lock");
    match fs::remove_file(&path) {
        Ok(()) => Ok(()),
        Err(source) if source.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(BuildError::RemoveRunnerLock { path, source }),
    }
}

fn relativize_project(project: &RunnerProject, output_dir: &Path) -> RunnerProject {
    let mut project = project.clone();
    project.scenario_path = relative_path_string(output_dir, Path::new(&project.scenario_path));
    for dependency in &mut project.dependencies {
        if let CrateDependencySource::Path { path } = &mut dependency.source {
            *path = relative_path_string(output_dir, Path::new(path));
        }
    }
    project
}

fn relative_path_string(from: &Path, to: &Path) -> String {
    let from = absolute_path(from);
    let to = absolute_path(to);

    let from_components: Vec<_> = from.components().collect();
    let to_components: Vec<_> = to.components().collect();
    if from_components.first() != to_components.first() {
        return to.as_path().to_string_lossy().replace('\\', "/");
    }
    let mut common = 0;
    while common < from_components.len()
        && common < to_components.len()
        && from_components[common] == to_components[common]
    {
        common += 1;
    }

    let mut result = PathBuf::new();
    for _ in common..from_components.len() {
        result.push("..");
    }
    for component in &to_components[common..] {
        result.push(component.as_os_str());
    }
    result.to_string_lossy().replace('\\', "/")
}

fn absolute_path(path: &Path) -> PathBuf {
    if path.is_absolute() {
        return path.to_path_buf();
    }
    std::env::current_dir()
        .map(|cwd| cwd.join(path))
        .unwrap_or_else(|_| path.to_path_buf())
}

fn validate_project(project: &RunnerProject) -> BuildResult<()> {
    validate_not_empty("runner crate name", &project.name)?;
    validate_not_empty("runner crate version", &project.version)?;
    if let Some(registry) = &project.registry {
        validate_not_empty("registry name", &registry.name)?;
        validate_not_empty("registry index", &registry.index)?;
    }
    validate_not_empty("scenario path", &project.scenario_path)?;

    for dependency in &project.dependencies {
        validate_not_empty("dependency crate name", &dependency.name)?;
        match &dependency.source {
            CrateDependencySource::Registry { version, registry } => {
                validate_not_empty("dependency version", version)?;
                if let Some(registry) = registry {
                    validate_not_empty("dependency registry", registry)?;
                }
            }
            CrateDependencySource::Path { path } => {
                validate_not_empty("dependency path", path)?;
            }
        }
    }

    for install in &project.installs {
        validate_not_empty("package install crate name", &install.crate_name)?;
    }

    Ok(())
}

fn validate_not_empty(label: &str, value: &str) -> BuildResult<()> {
    if value.trim().is_empty() {
        return Err(BuildError::InvalidRunnerProject(format!(
            "{label} is empty"
        )));
    }

    Ok(())
}

fn render_cargo_toml(project: &RunnerProject) -> String {
    let mut output = String::new();
    output.push_str("[package]\n");
    output.push_str(&format!("name = {:?}\n", project.name));
    output.push_str(&format!("version = {:?}\n", project.version));
    output.push_str("edition = \"2021\"\n\n");
    output.push_str("[workspace]\n\n");
    output.push_str("[dependencies]\n");

    for dependency in sorted_dependencies(project) {
        output.push_str(&render_dependency(&dependency));
        output.push('\n');
    }

    output
}

fn render_dependency(dependency: &CrateDependency) -> String {
    let mut options = Vec::new();
    if !dependency.default_features {
        options.push("default-features = false".to_owned());
    }
    if !dependency.features.is_empty() {
        let features = dependency
            .features
            .iter()
            .map(|feature| format!("{:?}", feature))
            .collect::<Vec<_>>()
            .join(", ");
        options.push(format!("features = [{}]", features));
    }

    match &dependency.source {
        CrateDependencySource::Registry { version, registry } => {
            let mut fields = vec![format!("version = {:?}", version)];
            if let Some(registry) = registry {
                fields.push(format!("registry = {:?}", registry));
            }
            fields.extend(options);
            format!("{} = {{ {} }}", dependency.name, fields.join(", "))
        }
        CrateDependencySource::Path { path } => {
            let mut fields = vec![format!("path = {:?}", path)];
            fields.extend(options);
            format!("{} = {{ {} }}", dependency.name, fields.join(", "))
        }
    }
}

fn render_cargo_config(registry: &RegistryConfig) -> String {
    format!(
        "[registries.{}]\nindex = {:?}\n",
        registry.name, registry.index
    )
}

fn render_main_rs(project: &RunnerProject) -> String {
    let mut output = String::new();
    output.push_str("use std::path::PathBuf;\n\n");
    output.push_str("fn main() -> Result<(), Box<dyn std::error::Error>> {\n");
    output.push_str("    let scenario_path = std::env::args_os()\n");
    output.push_str("        .nth(1)\n");
    output.push_str("        .map(PathBuf::from)\n");
    output.push_str(&format!(
        "        .unwrap_or_else(|| PathBuf::from({:?}));\n\n",
        project.scenario_path
    ));
    output.push_str("    let scenario = duan::scenario::load_from_path(&scenario_path)?;\n");

    let installs = sorted_installs(&project.installs);
    if installs.is_empty() {
        output.push_str("    let registry = duan::packages::Registry::new();\n\n");
        output.push_str("    let factories = duan::packages::FactoryRegistry::new();\n\n");
    } else {
        output.push_str("    let registry = duan::packages::Registry::new()\n");
        for (index, install) in installs.iter().enumerate() {
            let suffix = if index + 1 == installs.len() {
                "?;"
            } else {
                "?"
            };
            output.push_str(&format!(
                "        .install({}::package()){}\n",
                crate_module_name(&install.crate_name),
                suffix
            ));
        }
        output.push('\n');

        output.push_str("    let factories = duan::packages::FactoryRegistry::new();\n");
        for install in &installs {
            output.push_str(&format!(
                "    let factories = {}::register_factories(factories)?;\n",
                crate_module_name(&install.crate_name),
            ));
        }
        output.push('\n');
    }

    output
        .push_str("    let projections = duan::packages::ProjectionRegistry::from_inventory();\n");
    output
        .push_str("    let report = duan::execution::Executor::new(registry).execute_recorded(\n");
    output.push_str("        &scenario,\n");
    output.push_str("        &scenario_path,\n");
    output.push_str("        &factories,\n");
    output.push_str("        &projections,\n");
    output.push_str("    )?;\n");
    output.push_str("    println!(\"{report:?}\");\n");
    output.push_str("    Ok(())\n");
    output.push_str("}\n\n");
    output
}

fn sorted_dependencies(project: &RunnerProject) -> Vec<CrateDependency> {
    let mut sorted = project.dependencies.clone();
    sorted.sort_by(|left, right| left.name.cmp(&right.name));
    sorted
}

fn sorted_installs(installs: &[PackageInstall]) -> Vec<&PackageInstall> {
    let mut sorted: Vec<_> = installs.iter().collect();
    sorted.sort_by(|left, right| left.crate_name.cmp(&right.crate_name));
    sorted
}

fn crate_module_name(crate_name: &str) -> String {
    crate_name.replace('-', "_")
}

fn write_file(path: PathBuf, content: Vec<u8>) -> BuildResult<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|source| BuildError::WriteRunnerFile {
            path: parent.to_path_buf(),
            source,
        })?;
    }

    fs::write(&path, content).map_err(|source| BuildError::WriteRunnerFile { path, source })
}
