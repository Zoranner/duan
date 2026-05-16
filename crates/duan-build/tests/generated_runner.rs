use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::Path;

use duan_build::{
    BuildError, BuildPlan, BuildProfile, BuildRegistry, GeneratedRunner, PackageDependency,
    RunnerBuildPlan,
};
use duan_scenario::load_yaml_str;

#[test]
fn build_plan_from_manifest_captures_generated_runner_inputs() {
    let manifest = tiny_manifest();
    let plan = BuildPlan::from_manifest(
        &manifest,
        "scenarios/tiny.duan",
        BuildRegistry::new(
            "duan-private",
            "sparse+https://registry.example.test/api/v1/crates/",
        ),
    );

    assert_eq!(plan.runner_crate_name(), "tiny-demo-runner");
    assert_eq!(plan.version(), env!("CARGO_PKG_VERSION"));
    assert_eq!(plan.scenario_path(), Path::new("scenarios/tiny.duan"));
    assert_eq!(
        plan.registry(),
        &BuildRegistry::new(
            "duan-private",
            "sparse+https://registry.example.test/api/v1/crates/"
        )
    );
    assert_eq!(
        plan.package_dependencies(),
        &[PackageDependency::new("tiny-motion", "0.1.0")]
    );
}

#[test]
fn generated_runner_writes_project_via_build_plan() {
    let manifest = tiny_manifest();
    let plan = BuildPlan::from_manifest(
        &manifest,
        "scenarios/tiny.duan",
        BuildRegistry::new(
            "duan-private",
            "sparse+https://registry.example.test/index/",
        ),
    );
    let tempdir = tempfile::tempdir().expect("create tempdir");

    let generated = GeneratedRunner::write(&plan, tempdir.path()).expect("write runner");

    assert_eq!(generated.output_dir(), tempdir.path());
    let cargo_toml =
        fs::read_to_string(generated.output_dir().join("Cargo.toml")).expect("read Cargo.toml");
    assert!(cargo_toml.contains("name = \"tiny-demo-runner\""));
    assert!(
        cargo_toml.contains("duan-runner = { version = \"0.1.0\", registry = \"duan-private\" }")
    );
    assert!(
        cargo_toml.contains("tiny-motion = { version = \"0.1.0\", registry = \"duan-private\" }")
    );

    let main_rs =
        fs::read_to_string(generated.output_dir().join("src/main.rs")).expect("read main.rs");
    assert!(main_rs.contains("PathBuf::from(\"scenarios/tiny.duan\")"));
    assert!(main_rs.contains("let factories = duan::catalog::FactoryRegistry::new();"));
    assert!(main_rs.contains("tiny_motion::register_factories(factories)?;"));
    assert!(main_rs.contains(
        "let report = duan_runner::Runner::new(registry).run_with_factories(&scenario, &factories)?;"
    ));
}

#[test]
fn generated_runner_writes_deterministic_project_files() {
    let manifest = tiny_manifest();
    let plan = BuildPlan::from_manifest(
        &manifest,
        "scenario/free-fall.duan",
        BuildRegistry::new(
            "duan-private",
            "sparse+https://registry.example.test/api/v1/crates/",
        ),
    );
    let tempdir = tempfile::tempdir().expect("create tempdir");

    GeneratedRunner::write(&plan, tempdir.path()).expect("write runner");
    GeneratedRunner::write(&plan, tempdir.path()).expect("rewrite runner");

    let cargo_toml =
        fs::read_to_string(tempdir.path().join("Cargo.toml")).expect("read Cargo.toml");
    assert_eq!(
        cargo_toml,
        r#"[package]
name = "tiny-demo-runner"
version = "0.1.0"
edition = "2021"

[dependencies]
duan = { version = "0.1.0", registry = "duan-private" }
duan-runner = { version = "0.1.0", registry = "duan-private" }
duan-scenario = { version = "0.1.0", registry = "duan-private" }
tiny-motion = { version = "0.1.0", registry = "duan-private" }
"#
    );

    let config_toml =
        fs::read_to_string(tempdir.path().join(".cargo/config.toml")).expect("read config");
    assert_eq!(
        config_toml,
        r#"[registries.duan-private]
index = "sparse+https://registry.example.test/api/v1/crates/"
"#
    );
}

#[test]
fn generated_runner_uses_path_overrides_for_local_development() {
    let manifest = local_tiny_manifest();
    let mut path_overrides = BTreeMap::new();
    path_overrides.insert("duan".to_string(), "../../packages/duan".into());
    path_overrides.insert(
        "duan-runner".to_string(),
        "../../packages/duan-runner".into(),
    );
    path_overrides.insert(
        "duan-scenario".to_string(),
        "../../packages/duan-scenario".into(),
    );
    path_overrides.insert("tiny-motion".to_string(), "../packages/tiny-motion".into());
    let plan = BuildPlan::from_manifest(
        &manifest,
        "scenarios/tiny.duan",
        BuildRegistry::new(
            "duan-private",
            "sparse+https://registry.example.test/index/",
        ),
    )
    .with_dependency_paths(path_overrides);
    let tempdir = tempfile::tempdir().expect("create tempdir");

    GeneratedRunner::write(&plan, tempdir.path()).expect("write runner");

    let cargo_toml =
        fs::read_to_string(tempdir.path().join("Cargo.toml")).expect("read Cargo.toml");
    assert!(cargo_toml.contains("duan = { path = \"../../packages/duan\" }"));
    assert!(cargo_toml.contains("duan-runner = { path = \"../../packages/duan-runner\" }"));
    assert!(cargo_toml.contains("duan-scenario = { path = \"../../packages/duan-scenario\" }"));
    assert!(cargo_toml.contains("tiny-motion = { path = \"../packages/tiny-motion\" }"));
    assert!(!cargo_toml.contains("tiny-motion = { version = "));
}

#[test]
fn runner_build_plan_requires_runner_manifest() {
    let tempdir = tempfile::tempdir().expect("create tempdir");
    let runner_dir = tempdir.path().join("missing-runner");

    let error =
        RunnerBuildPlan::new(&runner_dir, BuildProfile::Debug).expect_err("missing manifest");

    match error {
        BuildError::MissingRunnerManifest {
            runner_dir: error_runner_dir,
            manifest_path,
        } => {
            assert_eq!(error_runner_dir, runner_dir);
            assert_eq!(manifest_path, runner_dir.join("Cargo.toml"));
        }
        other => panic!("unexpected error: {other}"),
    }
}

#[test]
fn runner_build_plan_captures_debug_and_release_cargo_args() {
    let tempdir = tempfile::tempdir().expect("create tempdir");
    let runner_dir = tempdir.path().join("runner");
    fs::create_dir_all(&runner_dir).expect("create runner dir");
    fs::write(runner_dir.join("Cargo.toml"), "[package]\n").expect("write manifest");

    let debug_plan = RunnerBuildPlan::new(&runner_dir, BuildProfile::Debug).expect("debug plan");
    let release_plan =
        RunnerBuildPlan::new(&runner_dir, BuildProfile::Release).expect("release plan");

    assert_eq!(debug_plan.runner_dir(), runner_dir.as_path());
    assert_eq!(debug_plan.manifest_path(), runner_dir.join("Cargo.toml"));
    assert_eq!(
        debug_plan.cargo_args(),
        vec![
            OsString::from("build"),
            OsString::from("--manifest-path"),
            runner_dir.join("Cargo.toml").as_os_str().to_owned(),
        ]
    );
    assert_eq!(
        release_plan.cargo_args(),
        vec![
            OsString::from("build"),
            OsString::from("--manifest-path"),
            runner_dir.join("Cargo.toml").as_os_str().to_owned(),
            OsString::from("--release"),
        ]
    );
    assert_eq!(
        debug_plan.cargo_run_args(Path::new("scenario.duan")),
        vec![
            OsString::from("run"),
            OsString::from("--manifest-path"),
            runner_dir.join("Cargo.toml").as_os_str().to_owned(),
            OsString::from("--"),
            OsString::from("scenario.duan"),
        ]
    );
    assert_eq!(
        release_plan.cargo_run_args(Path::new("scenario.duan")),
        vec![
            OsString::from("run"),
            OsString::from("--manifest-path"),
            runner_dir.join("Cargo.toml").as_os_str().to_owned(),
            OsString::from("--release"),
            OsString::from("--"),
            OsString::from("scenario.duan"),
        ]
    );
}

#[test]
fn runner_build_command_can_use_configured_cargo_binary() {
    let tempdir = tempfile::tempdir().expect("create tempdir");
    let runner_dir = tempdir.path().join("runner");
    fs::create_dir_all(&runner_dir).expect("create runner dir");
    fs::write(runner_dir.join("Cargo.toml"), "[package]\n").expect("write manifest");
    let plan = RunnerBuildPlan::new(&runner_dir, BuildProfile::Debug).expect("build plan");

    let error = duan_build::BuildRunnerCommand::new(plan)
        .with_cargo_bin("__duan_missing_cargo_binary__")
        .run()
        .expect_err("missing cargo binary should fail before executing build");

    match error {
        BuildError::BuildRunnerStart { runner_dir: _, .. } => {}
        other => panic!("unexpected error: {other}"),
    }
}

fn tiny_manifest() -> duan_scenario::Manifest {
    load_yaml_str(
        r#"
scenario:
  id: tiny_demo
  package: tiny-motion

packages:
  - id: tiny-motion
    version: 0.1.0
"#,
    )
    .expect("load tiny manifest")
}

fn local_tiny_manifest() -> duan_scenario::Manifest {
    load_yaml_str(
        r#"
scenario:
  id: tiny_demo
  package: tiny-motion

packages:
  - id: tiny-motion
    path: ../packages/tiny-motion
"#,
    )
    .expect("load local tiny manifest")
}
