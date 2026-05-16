use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn duan() -> Command {
    Command::new(env!("CARGO_BIN_EXE_duan"))
}

fn workspace_path(path: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

#[test]
fn scenario_validate_accepts_example_manifest() {
    let scenario = workspace_path("examples/scenarios/free-fall/scenario.duan");
    let scenario_arg = scenario.to_string_lossy().into_owned();

    let output = duan()
        .args(["scenario", "validate", &scenario_arg])
        .output()
        .expect("run duan scenario validate");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        format!("valid: {scenario_arg}\n")
    );
}

#[test]
fn runner_generate_writes_project_without_building_it() {
    let tempdir = tempfile::tempdir().expect("create tempdir");
    let out_dir = tempdir.path().join("runner");
    let out_arg = out_dir.to_string_lossy().into_owned();
    let scenario = workspace_path("examples/scenarios/free-fall/scenario.duan");
    let scenario_arg = scenario.to_string_lossy().into_owned();

    let output = duan()
        .args([
            "runner",
            "generate",
            &scenario_arg,
            "--out",
            &out_arg,
            "--registry-name",
            "duan-private",
            "--registry-index",
            "sparse+https://registry.example.test/api/v1/crates/",
        ])
        .output()
        .expect("run duan runner generate");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains(&format!("generated: {out_arg}")));

    let cargo_toml = fs::read_to_string(out_dir.join("Cargo.toml")).expect("read Cargo.toml");
    assert!(cargo_toml.contains("name = \"free-fall-demo-runner\""));
    assert!(
        cargo_toml.contains("duan-runner = { version = \"0.1.0\", registry = \"duan-private\" }")
    );
    assert!(cargo_toml.contains(
        "example-freefall-physics = { version = \"0.1.0\", registry = \"duan-private\" }"
    ));

    let main_rs = fs::read_to_string(out_dir.join("src/main.rs")).expect("read main.rs");
    assert!(main_rs.contains("let scenario = duan_scenario::load_from_path(&scenario_path)?;"));
    assert!(main_rs.contains("let registry = duan::catalog::Registry::new()"));
    assert!(main_rs.contains("let factories = duan::catalog::FactoryRegistry::new();"));
    assert!(main_rs.contains("example_freefall_physics::register_factories(factories)?;"));
    assert!(main_rs.contains(
        "let report = duan_runner::Runner::new(registry).run_with_factories(&scenario, &factories)?;"
    ));
    assert!(main_rs.contains("println!(\"{report:?}\");"));
    assert!(!main_rs.contains("runner execution is not implemented in generated runner stub"));
}

#[test]
fn runner_generate_can_write_local_path_runner() {
    let tempdir = tempfile::tempdir().expect("create tempdir");
    let out_dir = tempdir.path().join("runner");
    let out_arg = out_dir.to_string_lossy().into_owned();
    let scenario = workspace_path("examples/scenarios/free-fall/scenario.duan");
    let scenario_arg = scenario.to_string_lossy().into_owned();
    let local_root = workspace_path(".");
    let local_root_arg = local_root.to_string_lossy().into_owned();

    let output = duan()
        .args([
            "runner",
            "generate",
            &scenario_arg,
            "--out",
            &out_arg,
            "--local-root",
            &local_root_arg,
        ])
        .output()
        .expect("run duan runner generate");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let cargo_toml = fs::read_to_string(out_dir.join("Cargo.toml")).expect("read Cargo.toml");
    assert!(cargo_toml.contains("duan = { path = "));
    assert!(cargo_toml.contains("packages/duan"));
    assert!(cargo_toml.contains("duan-runner = { path = "));
    assert!(cargo_toml.contains("packages/duan-runner"));
    assert!(cargo_toml.contains("duan-scenario = { path = "));
    assert!(cargo_toml.contains("packages/duan-scenario"));
    assert!(cargo_toml.contains("example-freefall-physics = { path = "));
    assert!(cargo_toml.contains("examples/packages/free-fall/body"));
}

#[test]
fn runner_generate_local_root_rejects_missing_dependencies() {
    let tempdir = tempfile::tempdir().expect("create tempdir");
    let out_dir = tempdir.path().join("runner");
    let out_arg = out_dir.to_string_lossy().into_owned();
    let scenario = workspace_path("examples/scenarios/free-fall/scenario.duan");
    let scenario_arg = scenario.to_string_lossy().into_owned();

    let output = duan()
        .args([
            "runner",
            "generate",
            &scenario_arg,
            "--out",
            &out_arg,
            "--local-root",
            &out_arg,
        ])
        .output()
        .expect("run duan runner generate");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("does not contain required crate"));
    assert!(stderr.contains("duan"));
}

#[test]
fn runner_generate_uses_default_output_under_scenario_directory() {
    let tempdir = tempfile::tempdir().expect("create tempdir");
    let scenario = tempdir.path().join("scenario.duan");
    fs::write(
        &scenario,
        r#"
scenario:
  id: tiny_demo
  package: tiny-motion

packages:
  - id: tiny-motion
    version: 0.1.0
"#,
    )
    .expect("write scenario");
    let scenario_arg = scenario.to_string_lossy().into_owned();

    let output = duan()
        .args(["runner", "generate", &scenario_arg])
        .output()
        .expect("run duan runner generate");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let default_out = tempdir.path().join(".duan/build/runner");
    assert!(default_out.join("Cargo.toml").is_file());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("generated: "));
    assert!(stdout.contains(".duan"));
    assert!(stdout.contains("runner"));
}

#[test]
fn package_inspect_reads_metadata_from_directory() {
    let tempdir = tempfile::tempdir().expect("create tempdir");
    write_free_fall_body_cache(tempdir.path());
    let package_dir = tempdir.path();
    let package_arg = package_dir.to_string_lossy().into_owned();

    let output = duan()
        .args(["package", "inspect", &package_arg])
        .output()
        .expect("run duan package inspect");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stdout),
        "package: example-freefall-physics\nversion: 0.1.0\ncrate: example-freefall-physics\nprovides: 4\n"
    );
}

#[test]
fn package_inspect_reads_metadata_from_file() {
    let tempdir = tempfile::tempdir().expect("create tempdir");
    write_free_fall_body_cache(tempdir.path());
    let package_file = tempdir.path().join("duan.toml");
    let package_arg = package_file.to_string_lossy().into_owned();

    let output = duan()
        .args(["package", "inspect", &package_arg])
        .output()
        .expect("run duan package inspect");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("crate: example-freefall-physics\n"));
}

#[test]
fn package_inspect_rejects_invalid_schema_metadata() {
    let tempdir = tempfile::tempdir().expect("create tempdir");
    let package_dir = tempdir.path();
    fs::write(
        package_dir.join("duan.toml"),
        r#"
[duan.package]
id = "demo-package"
version = "0.1.0"
name = "Demo Package"

[duan.rust]
crate = "demo-package"

[provides.components]
"demo-package/component" = "schemas/component.json"
"#,
    )
    .expect("write package metadata");
    fs::create_dir_all(package_dir.join("schemas")).expect("create schemas dir");
    fs::write(
        package_dir.join("schemas/component.json"),
        r#"
{
  "id": "demo-package/component",
  "kind": "entity"
}
"#,
    )
    .expect("write schema");

    let package_arg = package_dir.to_string_lossy().into_owned();
    let output = duan()
        .args(["package", "inspect", &package_arg])
        .output()
        .expect("run duan package inspect");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("demo-package/component"));
    assert!(stderr.contains("schemas/component.json"));
    assert!(stderr.contains("component"));
    assert!(stderr.contains("entity"));
}

#[test]
fn runner_build_requires_runner_manifest() {
    let tempdir = tempfile::tempdir().expect("create tempdir");
    let runner_dir = tempdir.path().join("missing-runner");
    let runner_arg = runner_dir.to_string_lossy().into_owned();

    let output = duan()
        .args(["runner", "build", &runner_arg])
        .output()
        .expect("run duan runner build");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("failed to build runner in directory"));
    assert!(stderr.contains("runner directory"));
    assert!(stderr.contains(&runner_arg));
    assert!(stderr.contains("Cargo.toml"));
}

#[test]
fn runner_build_rejects_missing_path_argument() {
    let output = duan()
        .args(["runner", "build"])
        .output()
        .expect("run duan runner build without path");

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("<RUNNER_DIR>"));
}

#[test]
fn deliver_copies_runner_scenario_and_writes_readme() {
    let tempdir = tempfile::tempdir().expect("create tempdir");
    let runner = tempdir.path().join("runner.exe");
    let scenario = tempdir.path().join("scenario.duan");
    let out_dir = tempdir.path().join("delivery");
    fs::write(&runner, "runner-binary").expect("write runner");
    fs::write(&scenario, "scenario: demo").expect("write scenario");

    let runner_arg = runner.to_string_lossy().into_owned();
    let scenario_arg = scenario.to_string_lossy().into_owned();
    let out_arg = out_dir.to_string_lossy().into_owned();
    let output = duan()
        .args([
            "deliver",
            &scenario_arg,
            "--runner",
            &runner_arg,
            "--out",
            &out_arg,
        ])
        .output()
        .expect("run duan deliver");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains(&format!("delivered: {out_arg}")));
    assert_eq!(
        fs::read_to_string(out_dir.join("runner.exe")).expect("read delivered runner"),
        "runner-binary"
    );
    assert_eq!(
        fs::read_to_string(out_dir.join("scenario/scenario.duan"))
            .expect("read delivered scenario"),
        "scenario: demo"
    );
    assert!(out_dir.join("runs").is_dir());
    let readme = fs::read_to_string(out_dir.join("README.md")).expect("read delivery README");
    assert!(readme.contains("scenario/scenario.duan"));
    assert!(readme.contains("客户可以修改 scenario"));
    assert!(readme.contains("不可修改 Rust 逻辑"));
    assert!(readme.contains("不可修改 package set"));
}

#[test]
fn deliver_error_mentions_scenario_runner_and_out_paths() {
    let tempdir = tempfile::tempdir().expect("create tempdir");
    let runner = tempdir.path().join("missing-runner.exe");
    let scenario = tempdir.path().join("scenario.duan");
    let out_dir = tempdir.path().join("delivery");
    let runner_arg = runner.to_string_lossy().into_owned();
    let scenario_arg = scenario.to_string_lossy().into_owned();
    let out_arg = out_dir.to_string_lossy().into_owned();

    let output = duan()
        .args([
            "deliver",
            &scenario_arg,
            "--runner",
            &runner_arg,
            "--out",
            &out_arg,
        ])
        .output()
        .expect("run duan deliver");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(&scenario_arg));
    assert!(stderr.contains(&runner_arg));
    assert!(stderr.contains(&out_arg));
}

#[test]
fn run_requires_generated_runner_manifest() {
    let tempdir = tempfile::tempdir().expect("create tempdir");
    let runner_dir = tempdir.path().join("missing-runner");
    let scenario = tempdir.path().join("scenario.duan");
    fs::write(&scenario, "scenario: demo").expect("write scenario");
    let runner_arg = runner_dir.to_string_lossy().into_owned();
    let scenario_arg = scenario.to_string_lossy().into_owned();

    let output = duan()
        .args(["run", &runner_arg, &scenario_arg])
        .output()
        .expect("run duan run");

    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("failed to run generated runner"));
    assert!(stderr.contains(&runner_arg));
    assert!(stderr.contains(&scenario_arg));
    assert!(stderr.contains("Cargo.toml"));
}

fn write_free_fall_body_cache(package_dir: &std::path::Path) {
    fs::write(
        package_dir.join("duan.toml"),
        r#"
[duan.package]
id = "example-freefall-physics"
version = "0.1.0"
name = "Free Fall Body"

[duan.rust]
crate = "example-freefall-physics"

[provides.components]
"example-freefall-physics/position-2" = "schemas/position-2.json"
"example-freefall-physics/velocity-2" = "schemas/velocity-2.json"
"example-freefall-physics/static-body" = "schemas/static-body.json"
"example-freefall-physics/collider" = "schemas/collider.json"
"#,
    )
    .expect("write generated package cache metadata");

    write_schema(
        package_dir,
        "schemas/position-2.json",
        "example-freefall-physics/position-2",
        "component",
    );
    write_schema(
        package_dir,
        "schemas/velocity-2.json",
        "example-freefall-physics/velocity-2",
        "component",
    );
    write_schema(
        package_dir,
        "schemas/static-body.json",
        "example-freefall-physics/static-body",
        "component",
    );
    write_schema(
        package_dir,
        "schemas/collider.json",
        "example-freefall-physics/collider",
        "component",
    );
}

fn write_schema(package_dir: &std::path::Path, relative_path: &str, id: &str, kind: &str) {
    let path = package_dir.join(relative_path);
    fs::create_dir_all(path.parent().expect("schema parent")).expect("create schema dir");
    fs::write(
        path,
        format!(
            r#"{{
  "id": "{id}",
  "kind": "{kind}"
}}"#
        ),
    )
    .expect("write generated schema cache");
}
