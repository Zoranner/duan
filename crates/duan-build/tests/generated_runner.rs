use std::fs;
use std::path::Path;

use duan_build::{BuildPlan, BuildRegistry, GeneratedRunner, PackageDependency};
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
    assert!(main_rs.contains("let report = duan_runner::Runner::new(registry).run(&scenario)?;"));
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
