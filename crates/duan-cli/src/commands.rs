use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use clap::{Args, Parser, Subcommand};
use duan_build::{
    BuildPlan, BuildProfile, BuildRegistry, BuildRunnerCommand, GeneratedRunner, RunnerBuildPlan,
};
use duan_catalog::PackageMetadata;
use duan_scenario::Manifest;

use crate::error::{CliError, Result};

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
    Scenario {
        #[command(subcommand)]
        command: ScenarioCommand,
    },
    Runner {
        #[command(subcommand)]
        command: RunnerCommand,
    },
    Package {
        #[command(subcommand)]
        command: PackageCommand,
    },
    Run(RunArgs),
    Deliver(DeliverArgs),
}

#[derive(Debug, Subcommand)]
enum ScenarioCommand {
    Validate(ScenarioPath),
}

#[derive(Debug, Subcommand)]
enum RunnerCommand {
    Generate(RunnerGenerateArgs),
    Build(RunnerBuildArgs),
}

#[derive(Debug, Subcommand)]
enum PackageCommand {
    Inspect(PackageInspectArgs),
}

#[derive(Debug, Args)]
struct ScenarioPath {
    scenario: PathBuf,
}

#[derive(Debug, Args)]
struct RunnerGenerateArgs {
    scenario: PathBuf,

    #[arg(long)]
    out: Option<PathBuf>,

    #[arg(long, default_value = "duan-private")]
    registry_name: String,

    #[arg(
        long,
        default_value = "sparse+https://registry.example.test/api/v1/crates/"
    )]
    registry_index: String,

    #[arg(long)]
    local_root: Option<PathBuf>,
}

#[derive(Debug, Args)]
struct RunnerBuildArgs {
    runner_dir: PathBuf,

    #[arg(long)]
    release: bool,
}

#[derive(Debug, Args)]
struct DeliverArgs {
    scenario: PathBuf,

    #[arg(long)]
    runner: PathBuf,

    #[arg(long)]
    out: PathBuf,
}

#[derive(Debug, Args)]
struct RunArgs {
    runner_dir: PathBuf,

    scenario: PathBuf,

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
        Some(Commands::Scenario { command }) => run_scenario(command),
        Some(Commands::Runner { command }) => run_runner(command),
        Some(Commands::Package { command }) => run_package(command),
        Some(Commands::Run(args)) => run_generated_runner(args),
        Some(Commands::Deliver(args)) => run_deliver(args),
        None => Ok(()),
    }
}

fn run_scenario(command: ScenarioCommand) -> Result<()> {
    match command {
        ScenarioCommand::Validate(args) => {
            load_scenario(&args.scenario)?;
            println!("valid: {}", args.scenario.display());
            Ok(())
        }
    }
}

fn run_runner(command: RunnerCommand) -> Result<()> {
    match command {
        RunnerCommand::Generate(args) => {
            let manifest = load_scenario(&args.scenario)?;
            let output_dir = args
                .out
                .unwrap_or_else(|| default_runner_output(&args.scenario));
            let plan = BuildPlan::from_manifest(
                &manifest,
                &args.scenario,
                BuildRegistry::new(args.registry_name, args.registry_index),
            );
            let plan = if let Some(local_root) = args.local_root {
                plan.with_dependency_paths(local_dependency_paths(&local_root, &manifest)?)
            } else {
                plan
            };
            GeneratedRunner::write(&plan, &output_dir).map_err(|source| {
                CliError::GenerateRunner {
                    scenario: args.scenario,
                    output_dir: output_dir.clone(),
                    source: Box::new(source),
                }
            })?;
            println!("generated: {}", output_dir.display());
            Ok(())
        }
        RunnerCommand::Build(args) => build_runner(&args.runner_dir, args.release),
    }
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
    local_root: &Path,
    manifest: &Manifest,
) -> Result<BTreeMap<String, PathBuf>> {
    let local_root = absolute_path(local_root)?;
    let mut paths = BTreeMap::new();
    collect_cargo_package_paths(&local_root.join("packages"), &mut paths)?;
    collect_cargo_package_paths(&local_root.join("examples").join("packages"), &mut paths)?;
    for crate_name in required_local_crates(manifest) {
        if !paths.contains_key(&crate_name) {
            return Err(CliError::MissingLocalDependency {
                root: local_root,
                crate_name,
            });
        }
    }
    Ok(paths)
}

fn required_local_crates(manifest: &Manifest) -> Vec<String> {
    let mut crates = vec![
        "duan".to_string(),
        "duan-runner".to_string(),
        "duan-scenario".to_string(),
    ];
    crates.extend(manifest.packages.iter().map(|package| {
        package
            .id
            .chars()
            .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '-' })
            .collect::<String>()
    }));
    crates
}

fn absolute_path(path: &Path) -> Result<PathBuf> {
    if path.is_absolute() {
        return Ok(path.to_path_buf());
    }

    std::env::current_dir()
        .map(|current_dir| current_dir.join(path))
        .map_err(|source| CliError::ReadLocalRoot {
            root: path.to_path_buf(),
            source,
        })
}

fn collect_cargo_package_paths(root: &Path, paths: &mut BTreeMap<String, PathBuf>) -> Result<()> {
    if !root.is_dir() {
        return Ok(());
    }

    let entries = fs::read_dir(root).map_err(|source| CliError::ReadLocalRoot {
        root: root.to_path_buf(),
        source,
    })?;

    for entry in entries {
        let entry = entry.map_err(|source| CliError::ReadLocalRoot {
            root: root.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        if path.is_dir() {
            let manifest = path.join("Cargo.toml");
            if manifest.is_file() {
                if let Some(crate_name) = read_cargo_package_name(&manifest)? {
                    paths.insert(crate_name, path);
                }
            } else {
                collect_cargo_package_paths(&path, paths)?;
            }
        }
    }

    Ok(())
}

fn read_cargo_package_name(manifest: &Path) -> Result<Option<String>> {
    let content = fs::read_to_string(manifest).map_err(|source| CliError::ReadLocalRoot {
        root: manifest.to_path_buf(),
        source,
    })?;
    let mut in_package = false;

    for line in content.lines() {
        let line = line.trim();
        if line == "[package]" {
            in_package = true;
            continue;
        }
        if in_package && line.starts_with('[') {
            return Ok(None);
        }
        if in_package {
            if let Some(value) = line.strip_prefix("name") {
                if let Some(value) = value.trim_start().strip_prefix('=') {
                    let value = value.trim().trim_matches('"');
                    if !value.is_empty() {
                        return Ok(Some(value.to_string()));
                    }
                }
            }
        }
    }

    Ok(None)
}

fn build_runner(runner_dir: &Path, release: bool) -> Result<()> {
    let profile = BuildProfile::from_release_flag(release);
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

fn run_deliver(args: DeliverArgs) -> Result<()> {
    deliver_runner(&args.scenario, &args.runner, &args.out)?;
    println!("delivered: {}", args.out.display());
    Ok(())
}

fn run_generated_runner(args: RunArgs) -> Result<()> {
    let profile = BuildProfile::from_release_flag(args.release);
    let plan =
        RunnerBuildPlan::new(&args.runner_dir, profile).map_err(|source| CliError::RunRunner {
            runner_dir: args.runner_dir.clone(),
            scenario: args.scenario.clone(),
            source: Box::new(source),
        })?;
    BuildRunnerCommand::new(plan)
        .run_scenario(&args.scenario)
        .run()
        .map_err(|source| CliError::RunRunner {
            runner_dir: args.runner_dir.clone(),
            scenario: args.scenario.clone(),
            source: Box::new(source),
        })?;

    println!(
        "ran: {} {}",
        args.runner_dir.display(),
        args.scenario.display()
    );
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
    let scenario_dir = out_dir.join("scenario");
    let runs_dir = out_dir.join("runs");

    fs::create_dir_all(&scenario_dir).map_err(|source| CliError::DeliverRunner {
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
    fs::copy(scenario, scenario_dir.join(scenario_name)).map_err(|source| {
        CliError::DeliverRunner {
            scenario: scenario.to_path_buf(),
            runner: runner.to_path_buf(),
            out_dir: out_dir.to_path_buf(),
            source,
        }
    })?;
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

fn delivery_readme(runner_name: impl AsRef<str>, scenario_name: impl AsRef<str>) -> String {
    format!(
        "# DUAN 交付包\n\n\
         - Runner: `{}`\n\
         - Scenario: `scenario/{}`\n\
         - Runs: `runs/`\n\n\
         客户可以修改 scenario 下的场景文件来调整参数和输入。\n\
         不可修改 Rust 逻辑，不可修改 package set；如需变更逻辑或包集合，请重新生成并构建 runner。\n",
        runner_name.as_ref(),
        scenario_name.as_ref()
    )
}

fn run_package(command: PackageCommand) -> Result<()> {
    match command {
        PackageCommand::Inspect(args) => {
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
    }
}

fn load_scenario(path: &Path) -> Result<Manifest> {
    duan_scenario::load_from_path(path).map_err(|source| CliError::LoadScenario {
        path: path.to_path_buf(),
        source,
    })
}
