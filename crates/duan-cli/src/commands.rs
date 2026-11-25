use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use clap::{Args, Parser, Subcommand};
use duan::packages::PackageMetadata;
use duan::scenario::{Manifest, ScenarioLock};

use crate::build::{
    BuildPlan, BuildProfile, BuildRegistry, BuildRunnerCommand, GeneratedRunner, RunnerBuildPlan,
};
use crate::error::{CliError, Result};
use crate::install;

#[derive(Debug, Parser)]
#[command(name = "duan", version, about = "DUAN platform command line")]
pub struct Cli {
    #[arg(long)]
    version_info: bool,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
enum Commands {
    Validate(ScenarioPath),
    Install(InstallArgs),
    Generate(GenerateArgs),
    Build(BuildArgs),
    Run(RunArgs),
    Inspect(PackageInspectArgs),
    Deliver(DeliverArgs),
}

#[derive(Debug, Args)]
struct ScenarioPath {
    scenario: PathBuf,
}

#[derive(Debug, Args)]
struct InstallArgs {
    scenario: PathBuf,

    #[arg(long)]
    locked: bool,

    #[arg(long)]
    offline: bool,

    #[arg(long = "registry", value_name = "NAME=INDEX")]
    registries: Vec<String>,
}

#[derive(Debug, Args)]
struct GenerateArgs {
    scenario: PathBuf,

    #[arg(long)]
    runner_dir: Option<PathBuf>,
}

#[derive(Debug, Args)]
struct BuildArgs {
    scenario: PathBuf,

    #[arg(long)]
    runner_dir: Option<PathBuf>,

    #[arg(long)]
    release: bool,
}

#[derive(Debug, Args)]
struct DeliverArgs {
    scenario: PathBuf,

    #[arg(long)]
    runner_binary: PathBuf,

    #[arg(long)]
    out: PathBuf,
}

#[derive(Debug, Args)]
struct RunArgs {
    scenario: PathBuf,

    #[arg(long)]
    runner_dir: Option<PathBuf>,

    #[arg(long)]
    release: bool,
}

#[derive(Debug, Args)]
struct PackageInspectArgs {
    path: PathBuf,
}

pub fn run(cli: Cli) -> Result<()> {
    if cli.version_info {
        println!("duan-cli {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    match cli.command {
        Some(Commands::Validate(args)) => run_validate(args),
        Some(Commands::Install(args)) => run_install(args),
        Some(Commands::Generate(args)) => run_generate(args),
        Some(Commands::Build(args)) => run_build(args),
        Some(Commands::Run(args)) => run_generated_runner(args),
        Some(Commands::Inspect(args)) => run_inspect(args),
        Some(Commands::Deliver(args)) => run_deliver(args),
        None => Ok(()),
    }
}

fn run_validate(args: ScenarioPath) -> Result<()> {
    load_scenario(&args.scenario)?;
    println!("valid: {}", args.scenario.display());
    Ok(())
}

fn run_generate(args: GenerateArgs) -> Result<()> {
    let manifest = load_scenario(&args.scenario)?;
    let lock = validate_scenario_lock(&args.scenario, &manifest)?;
    let resolved = lock
        .as_ref()
        .map(|lock| lock.resolved_versions())
        .unwrap_or_default();
    for package in &manifest.packages {
        if package.path.is_none() && !resolved.contains_key(&package.id) {
            return Err(CliError::MissingLockedVersion {
                package: package.id.clone(),
            });
        }
    }
    let output_dir = resolve_runner_dir(&args.scenario, args.runner_dir);
    let registry = build_registry(lock.as_ref())?;
    let plan = BuildPlan::from_manifest(&manifest, &args.scenario, registry, &resolved);
    let plan = plan.with_dependency_paths(local_dependency_paths(&args.scenario, &manifest)?);
    GeneratedRunner::write(&plan, &output_dir).map_err(|source| CliError::GenerateRunner {
        scenario: args.scenario.clone(),
        output_dir: output_dir.clone(),
        source: Box::new(source),
    })?;
    println!("generated: {}", output_dir.display());
    Ok(())
}

fn build_registry(lock: Option<&ScenarioLock>) -> Result<Option<BuildRegistry>> {
    let Some(lock) = lock else {
        return Ok(None);
    };
    match lock.registries.len() {
        0 => Ok(None),
        1 => {
            let (name, index) = lock.registries.iter().next().expect("one registry");
            Ok(Some(BuildRegistry::new(name.clone(), index.clone())))
        }
        _ => Err(CliError::MultipleRegistries),
    }
}

fn run_install(args: InstallArgs) -> Result<()> {
    let manifest = load_scenario(&args.scenario)?;
    let options = install::InstallOptions {
        locked: args.locked,
        offline: args.offline,
        registry_overrides: parse_registry_overrides(&args.registries)?,
    };
    let lock = install::install(
        &args.scenario,
        &manifest,
        &options,
        &install::CargoResolver::new(),
    )
    .map_err(|source| CliError::InstallScenario {
        scenario: args.scenario.clone(),
        source: Box::new(source),
    })?;
    lock.write(&args.scenario)?;
    println!("installed: {} packages", lock.packages.len());
    println!("lock: {}", ScenarioLock::path(&args.scenario).display());
    Ok(())
}

fn parse_registry_overrides(values: &[String]) -> Result<BTreeMap<String, String>> {
    let mut overrides = BTreeMap::new();
    for value in values {
        let Some((name, index)) = value.split_once('=') else {
            return Err(CliError::InvalidRegistryOption {
                value: value.clone(),
            });
        };
        let name = name.trim();
        let index = index.trim();
        if name.is_empty() || index.is_empty() {
            return Err(CliError::InvalidRegistryOption {
                value: value.clone(),
            });
        }
        overrides.insert(name.to_owned(), index.to_owned());
    }
    Ok(overrides)
}

fn run_build(args: BuildArgs) -> Result<()> {
    let manifest = load_scenario(&args.scenario)?;
    ensure_scenario_lock(&args.scenario, &manifest)?;
    let runner_dir = resolve_runner_dir(&args.scenario, args.runner_dir);
    let lock_text = fs::read_to_string(ScenarioLock::path(&args.scenario)).ok();
    build_runner(&runner_dir, args.release, &manifest, lock_text.as_deref())
}

fn validate_scenario_lock(scenario: &Path, manifest: &Manifest) -> Result<Option<ScenarioLock>> {
    match ScenarioLock::load(scenario)? {
        Some(lock) => {
            lock.validate(manifest)?;
            Ok(Some(lock))
        }
        None if manifest
            .packages
            .iter()
            .any(|package| package.path.is_none()) =>
        {
            Err(CliError::MissingInstallLock {
                path: ScenarioLock::path(scenario),
            })
        }
        None => Ok(None),
    }
}

fn ensure_scenario_lock(scenario: &Path, manifest: &Manifest) -> Result<()> {
    validate_scenario_lock(scenario, manifest).map(|_| ())
}

fn resolve_runner_dir(scenario: &Path, explicit: Option<PathBuf>) -> PathBuf {
    explicit.unwrap_or_else(|| default_runner_output(scenario))
}

fn default_runner_output(scenario: &Path) -> PathBuf {
    scenario
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(".duan")
        .join("build")
        .join("runner")
}

fn local_dependency_paths(
    scenario: &Path,
    manifest: &Manifest,
) -> Result<BTreeMap<String, PathBuf>> {
    let scenario_dir = scenario.parent().unwrap_or_else(|| Path::new("."));
    let mut paths = BTreeMap::new();
    for package in &manifest.packages {
        if let Some(path) = &package.path {
            paths.insert(
                crate_name_from_package_id(&package.id),
                absolute_scenario_path(scenario_dir, Path::new(path), scenario)?,
            );
        }
    }
    if !paths.is_empty() {
        let package_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
        paths.insert("duan".to_string(), package_dir.join("../duan"));
    }
    Ok(paths)
}

fn absolute_scenario_path(scenario_dir: &Path, path: &Path, scenario: &Path) -> Result<PathBuf> {
    let path = scenario_dir.join(path);
    if path.is_absolute() {
        return Ok(path);
    }

    std::env::current_dir()
        .map(|current_dir| current_dir.join(&path))
        .map_err(|source| CliError::ResolveScenarioPackagePath {
            scenario: scenario.to_path_buf(),
            path: path.to_path_buf(),
            source,
        })
}

fn crate_name_from_package_id(id: &str) -> String {
    id.chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' })
        .collect()
}

fn build_runner(
    runner_dir: &Path,
    release: bool,
    manifest: &Manifest,
    lock: Option<&str>,
) -> Result<()> {
    let profile = BuildProfile::from_release_flag(release);
    let key = crate::build::cache_key(
        manifest,
        profile,
        &target_triple(),
        &toolchain_version(),
        lock,
    );
    write_cache_key(runner_dir, &key)?;
    let plan =
        RunnerBuildPlan::new(runner_dir, profile).map_err(|source| CliError::BuildRunner {
            runner_dir: runner_dir.to_path_buf(),
            source: Box::new(source),
        })?;
    BuildRunnerCommand::new(plan)
        .run()
        .map_err(|source| CliError::BuildRunner {
            runner_dir: runner_dir.to_path_buf(),
            source: Box::new(source),
        })?;

    println!("built: {}", runner_dir.display());
    Ok(())
}

fn target_triple() -> String {
    std::env::var("CARGO_BUILD_TARGET").unwrap_or_else(|_| "host".to_owned())
}

fn toolchain_version() -> String {
    std::process::Command::new("rustc")
        .arg("--version")
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        .unwrap_or_else(|| "unknown".to_owned())
}

fn write_cache_key(runner_dir: &Path, key: &str) -> Result<()> {
    let cache_dir = runner_dir
        .parent()
        .and_then(|path| path.parent())
        .unwrap_or_else(|| Path::new("."))
        .join("cache");
    fs::create_dir_all(&cache_dir).map_err(|source| CliError::CacheKey {
        path: cache_dir.clone(),
        source,
    })?;
    let path = cache_dir.join("build-key");
    fs::write(&path, format!("{key}\n")).map_err(|source| CliError::CacheKey { path, source })
}

fn run_deliver(args: DeliverArgs) -> Result<()> {
    let manifest = load_scenario(&args.scenario)?;
    ensure_scenario_lock(&args.scenario, &manifest)?;
    deliver_runner(&args.scenario, &args.runner_binary, &args.out)?;
    println!("delivered: {}", args.out.display());
    Ok(())
}

fn run_generated_runner(args: RunArgs) -> Result<()> {
    let manifest = load_scenario(&args.scenario)?;
    ensure_scenario_lock(&args.scenario, &manifest)?;
    let runner_dir = resolve_runner_dir(&args.scenario, args.runner_dir);
    let profile = BuildProfile::from_release_flag(args.release);
    let lock_text = fs::read_to_string(ScenarioLock::path(&args.scenario)).ok();
    let key = crate::build::cache_key(
        &manifest,
        profile,
        &target_triple(),
        &toolchain_version(),
        lock_text.as_deref(),
    );
    write_cache_key(&runner_dir, &key)?;
    let plan =
        RunnerBuildPlan::new(&runner_dir, profile).map_err(|source| CliError::RunRunner {
            runner_dir: runner_dir.clone(),
            scenario: args.scenario.clone(),
            source: Box::new(source),
        })?;
    BuildRunnerCommand::new(plan)
        .run_scenario(&args.scenario)
        .run()
        .map_err(|source| CliError::RunRunner {
            runner_dir: runner_dir.clone(),
            scenario: args.scenario.clone(),
            source: Box::new(source),
        })?;

    println!("ran: {}", args.scenario.display());
    Ok(())
}

fn deliver_runner(scenario: &Path, runner: &Path, out_dir: &Path) -> Result<()> {
    let scenario_name = scenario
        .file_name()
        .ok_or_else(|| CliError::InvalidDeliveryPath {
            scenario: scenario.to_path_buf(),
            runner: runner.to_path_buf(),
            out_dir: out_dir.to_path_buf(),
            detail: "scenario path has no file name",
        })?;
    let runner_name = runner
        .file_name()
        .ok_or_else(|| CliError::InvalidDeliveryPath {
            scenario: scenario.to_path_buf(),
            runner: runner.to_path_buf(),
            out_dir: out_dir.to_path_buf(),
            detail: "runner path has no file name",
        })?;
    let runs_dir = out_dir.join("runs");

    fs::create_dir_all(out_dir).map_err(|source| CliError::DeliverRunner {
        scenario: scenario.to_path_buf(),
        runner: runner.to_path_buf(),
        out_dir: out_dir.to_path_buf(),
        source,
    })?;
    fs::create_dir_all(&runs_dir).map_err(|source| CliError::DeliverRunner {
        scenario: scenario.to_path_buf(),
        runner: runner.to_path_buf(),
        out_dir: out_dir.to_path_buf(),
        source,
    })?;
    fs::copy(runner, out_dir.join(runner_name)).map_err(|source| CliError::DeliverRunner {
        scenario: scenario.to_path_buf(),
        runner: runner.to_path_buf(),
        out_dir: out_dir.to_path_buf(),
        source,
    })?;
    fs::copy(scenario, out_dir.join(scenario_name)).map_err(|source| CliError::DeliverRunner {
        scenario: scenario.to_path_buf(),
        runner: runner.to_path_buf(),
        out_dir: out_dir.to_path_buf(),
        source,
    })?;
    let lock_path = ScenarioLock::path(scenario);
    if !lock_path.is_file() {
        return Err(CliError::MissingScenarioLock { path: lock_path });
    }
    fs::copy(&lock_path, out_dir.join("duan.lock")).map_err(|source| CliError::DeliverAsset {
        path: lock_path.clone(),
        out_dir: out_dir.to_path_buf(),
        source,
    })?;
    if let Some(license) = license_source(scenario) {
        fs::copy(&license, out_dir.join("LICENSE")).map_err(|source| CliError::DeliverAsset {
            path: license.clone(),
            out_dir: out_dir.to_path_buf(),
            source,
        })?;
    }
    let schemas = scenario
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("schemas");
    if schemas.is_dir() {
        copy_dir_all(&schemas, &out_dir.join("schemas")).map_err(|source| {
            CliError::DeliverAsset {
                path: schemas.clone(),
                out_dir: out_dir.to_path_buf(),
                source,
            }
        })?;
    }
    let assets = scenario
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join("assets");
    if assets.is_dir() {
        copy_dir_all(&assets, &out_dir.join("assets")).map_err(|source| {
            CliError::DeliverAsset {
                path: assets.clone(),
                out_dir: out_dir.to_path_buf(),
                source,
            }
        })?;
    }
    fs::write(
        out_dir.join("README.md"),
        delivery_readme(
            runner_name.to_string_lossy(),
            scenario_name.to_string_lossy(),
        ),
    )
    .map_err(|source| CliError::DeliverRunner {
        scenario: scenario.to_path_buf(),
        runner: runner.to_path_buf(),
        out_dir: out_dir.to_path_buf(),
        source,
    })?;

    Ok(())
}

fn license_source(scenario: &Path) -> Option<PathBuf> {
    let mut current = scenario.parent();
    while let Some(dir) = current {
        let candidate = dir.join("LICENSE");
        if candidate.is_file() {
            return Some(candidate);
        }
        current = dir.parent();
    }

    let bundled = Path::new(env!("CARGO_MANIFEST_DIR")).join("../duan/LICENSE");
    bundled.is_file().then_some(bundled)
}

fn copy_dir_all(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir_all(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

fn delivery_readme(runner_name: impl AsRef<str>, scenario_name: impl AsRef<str>) -> String {
    format!(
        "# DUAN 交付包\n\n\
         - Runner: `{}`\n\
         - Scenario: `{}`\n\
         - Runs: `runs/`\n\n\
         客户可以修改交付包根目录的场景文件来调整参数和输入。\n\
         不可修改 Rust 逻辑，不可修改 package set；如需变更逻辑或包集合，请重新生成并构建 runner。\n",
        runner_name.as_ref(),
        scenario_name.as_ref()
    )
}

fn run_inspect(args: PackageInspectArgs) -> Result<()> {
    let (metadata, base_path) =
        PackageMetadata::load_with_base_path(&args.path).map_err(|source| {
            CliError::ReadPackage {
                path: args.path.clone(),
                source: Box::new(source),
            }
        })?;
    metadata
        .validate_schema_files(&base_path)
        .map_err(|source| CliError::ReadPackage {
            path: args.path.clone(),
            source: Box::new(source),
        })?;
    println!("package: {}", metadata.package_id());
    println!("version: {}", metadata.package_version());
    println!("crate: {}", metadata.rust_crate());
    println!("provides: {}", metadata.provides_count());
    Ok(())
}

fn load_scenario(path: &Path) -> Result<Manifest> {
    duan::scenario::load_from_path(path).map_err(|source| CliError::LoadScenario {
        path: path.to_path_buf(),
        source,
    })
}
