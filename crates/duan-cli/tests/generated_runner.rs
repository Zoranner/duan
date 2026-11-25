use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::Path;

use duan::scenario::load_yaml_str;
use duan_cli::build::{
    BuildError, BuildPlan, BuildProfile, BuildRegistry, BuildRunnerCommand, GeneratedRunner,
    PackageDependency, RunnerBuildPlan,
};

#[test]
fn build_plan_from_manifest_captures_generated_runner_inputs() {
    let manifest = tiny_manifest();
    let plan = BuildPlan::from_manifest(
        &manifest,
        "scenarios/tiny.duan",
        Some(BuildRegistry::new(
            "duan-private",
            "sparse+https://registry.example.test/api/v1/crates/",
        )),
        &BTreeMap::from([("tiny-motion".to_owned(), "0.1.0".to_owned())]),
    );

    assert_eq!(plan.runner_crate_name(), "tiny-demo-runner");
    assert_eq!(plan.version(), env!("CARGO_PKG_VERSION"));
    assert_eq!(plan.scenario_path(), Path::new("scenarios/tiny.duan"));
    assert_eq!(
        plan.registry(),
        Some(&BuildRegistry::new(
            "duan-private",
            "sparse+https://registry.example.test/api/v1/crates/"
        ))
    );
    assert_eq!(
        plan.package_dependencies(),
        &[PackageDependency::new("tiny-motion", "0.1.0")]
    );
}

#[test]
fn build_plan_uses_resolved_versions() {
    let manifest = tiny_manifest();
    let resolved = BTreeMap::from([("tiny-motion".to_owned(), "0.1.3".to_owned())]);
    let plan = BuildPlan::from_manifest(
        &manifest,
        "scenarios/tiny.duan",
        Some(BuildRegistry::new(
            "duan-private",
            "sparse+https://registry.example.test/index/",
        )),
        &resolved,
    );

    assert_eq!(
        plan.package_dependencies(),
        &[PackageDependency::new("tiny-motion", "0.1.3")]
    );
}

#[test]
fn generated_runner_writes_project_via_build_plan() {
    let manifest = tiny_manifest();
    let plan = BuildPlan::from_manifest(
        &manifest,
        "scenarios/tiny.duan",
        Some(BuildRegistry::new(
            "duan-private",
            "sparse+https://registry.example.test/index/",
        )),
        &BTreeMap::from([("tiny-motion".to_owned(), "0.1.0".to_owned())]),
    );
    let tempdir = tempfile::tempdir().expect("create tempdir");

    let generated = GeneratedRunner::write(&plan, tempdir.path()).expect("write runner");

    assert_eq!(generated.output_dir(), tempdir.path());
    let cargo_toml =
        fs::read_to_string(generated.output_dir().join("Cargo.toml")).expect("read Cargo.toml");
    assert!(cargo_toml.contains("name = \"tiny-demo-runner\""));
    assert!(cargo_toml.contains(
        "duan = { version = \"0.1.0\", registry = \"duan-private\", default-features = false, features = [\"execution\"] }"
    ));
    assert!(!cargo_toml.contains("duan-exec = "));
    assert!(!cargo_toml.contains("duan-scenario = "));
    assert!(cargo_toml.contains("tiny-motion = { version = \"0.1.0\" }"));

    let main_rs =
        fs::read_to_string(generated.output_dir().join("src/main.rs")).expect("read main.rs");
    assert!(main_rs.contains("tiny.duan"));
    assert!(main_rs.contains("let factories = duan::packages::FactoryRegistry::new();"));
    assert!(main_rs.contains("tiny_motion::register_factories(factories)?;"));
    assert!(
        main_rs.contains("let projections = duan::packages::ProjectionRegistry::from_inventory();")
    );
    assert!(main_rs.contains("execute_recorded("));
    assert!(main_rs.contains("&scenario_path,"));
}

#[test]
fn generated_runner_removes_stale_lockfile() {
    let manifest = tiny_manifest();
    let plan = BuildPlan::from_manifest(
        &manifest,
        "scenarios/tiny.duan",
        Some(BuildRegistry::new(
            "duan-private",
            "sparse+https://registry.example.test/index/",
        )),
        &BTreeMap::from([("tiny-motion".to_owned(), "0.1.0".to_owned())]),
    );
    let tempdir = tempfile::tempdir().expect("create tempdir");
    fs::write(
        tempdir.path().join("Cargo.lock"),
        "stale lock from an earlier runner",
    )
    .expect("write stale lock");

    GeneratedRunner::write(&plan, tempdir.path()).expect("write runner");

    assert!(!tempdir.path().join("Cargo.lock").exists());
}

#[test]
fn runner_build_uses_locked_when_lockfile_exists() {
    let tempdir = tempfile::tempdir().expect("create tempdir");
    fs::write(
        tempdir.path().join("Cargo.toml"),
        "[package]\nname = \"runner\"\nversion = \"0.1.0\"\n",
    )
    .expect("write manifest");
    let plan = RunnerBuildPlan::new(tempdir.path(), BuildProfile::Debug).expect("runner plan");

    assert!(!plan
        .cargo_args()
        .iter()
        .any(|arg| arg.to_string_lossy() == "--locked"));

    fs::write(tempdir.path().join("Cargo.lock"), "").expect("write lockfile");

    assert!(plan
        .cargo_args()
        .iter()
        .any(|arg| arg.to_string_lossy() == "--locked"));
    assert!(plan
        .cargo_run_args(Path::new("scenario.duan"))
        .iter()
        .any(|arg| arg.to_string_lossy() == "--locked"));
}

#[test]
fn generated_runner_uses_paths_relative_to_output_dir() {
    let manifest = tiny_manifest();
    let repo_root = std::env::current_dir().expect("repo root");
    let scenario = repo_root.join("examples/scenarios/free-fall/scenario.duan");
    let plan = BuildPlan::from_manifest(
        &manifest,
        &scenario,
        Some(BuildRegistry::new(
            "duan-private",
            "sparse+https://registry.example.test/index/",
        )),
        &BTreeMap::from([("tiny-motion".to_owned(), "0.1.0".to_owned())]),
    )
    .with_dependency_paths(BTreeMap::from([(
        "duan".to_owned(),
        repo_root.join("crates/duan"),
    )]));
    let tempdir = repo_root.join(format!("target/runner-path-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tempdir);
    fs::create_dir_all(&tempdir).expect("create tempdir");

    GeneratedRunner::write(&plan, &tempdir).expect("write runner");

    let cargo_toml = fs::read_to_string(tempdir.join("Cargo.toml")).expect("read Cargo.toml");
    let main_rs = fs::read_to_string(tempdir.join("src/main.rs")).expect("read main.rs");

    assert!(!cargo_toml.contains("E:/"));
    assert!(!cargo_toml.contains("C:/"));
    assert!(!cargo_toml.contains("D:/"));
    assert!(!main_rs.contains("E:\\\\"));
    assert!(cargo_toml.contains("path = \".."));

    fs::remove_dir_all(&tempdir).expect("cleanup tempdir");
}

#[test]
fn generated_runner_writes_deterministic_project_files() {
    let manifest = tiny_manifest();
    let plan = BuildPlan::from_manifest(
        &manifest,
        "scenario/free-fall.duan",
        Some(BuildRegistry::new(
            "duan-private",
            "sparse+https://registry.example.test/api/v1/crates/",
        )),
        &BTreeMap::from([("tiny-motion".to_owned(), "0.1.0".to_owned())]),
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

[workspace]

[dependencies]
duan = { version = "0.1.0", registry = "duan-private", default-features = false, features = ["execution"] }
tiny-motion = { version = "0.1.0" }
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
    let repo_root = std::env::current_dir().expect("repo root");
    let mut path_overrides = BTreeMap::new();
    path_overrides.insert("duan".to_string(), repo_root.join("crates/duan"));
    path_overrides.insert(
        "tiny-motion".to_string(),
        repo_root.join("packages/tiny-motion"),
    );
    let plan = BuildPlan::from_manifest(
        &manifest,
        "scenarios/tiny.duan",
        Some(BuildRegistry::new(
            "duan-private",
            "sparse+https://registry.example.test/index/",
        )),
        &BTreeMap::new(),
    )
    .with_dependency_paths(path_overrides);
    let tempdir = repo_root.join(format!("target/path-override-test-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tempdir);
    fs::create_dir_all(&tempdir).expect("create tempdir");

    GeneratedRunner::write(&plan, &tempdir).expect("write runner");

    let cargo_toml = fs::read_to_string(tempdir.join("Cargo.toml")).expect("read Cargo.toml");
    assert!(cargo_toml.contains("duan = { path = \".."));
    assert!(cargo_toml.contains("/crates/duan\", default-features = false"));
    assert!(!cargo_toml.contains("duan-exec = "));
    assert!(!cargo_toml.contains("duan-scenario = "));
    assert!(cargo_toml.contains("/packages/tiny-motion\" }"));
    assert!(!cargo_toml.contains("tiny-motion = { version = "));

    fs::remove_dir_all(&tempdir).expect("cleanup tempdir");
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

    let error = BuildRunnerCommand::new(plan)
        .with_cargo_bin("__duan_missing_cargo_binary__")
        .run()
        .expect_err("missing cargo binary should fail before executing build");

    match error {
        BuildError::BuildRunnerStart { .. } => {}
        other => panic!("unexpected error: {other}"),
    }
}

fn tiny_manifest() -> duan::scenario::Manifest {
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

fn local_tiny_manifest() -> duan::scenario::Manifest {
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
