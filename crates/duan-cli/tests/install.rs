use std::fs;
use std::process::Command;

fn duan() -> Command {
    Command::new(env!("CARGO_BIN_EXE_duan"))
}

#[test]
fn install_writes_path_only_lock() {
    let tempdir = tempfile::tempdir().expect("tempdir");
    let scenario = tempdir.path().join("scenario.duan");
    fs::write(
        &scenario,
        r#"
scenario:
  id: demo
  package: demo
packages:
  - id: demo-local
    path: ../local
"#,
    )
    .expect("scenario");

    let output = duan()
        .args(["install", &scenario.to_string_lossy()])
        .output()
        .expect("duan install");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let lock = fs::read_to_string(tempdir.path().join("duan.lock")).expect("lock");
    assert!(lock.contains("\"version\": 2"));
    assert!(lock.contains("\"source\": \"path:../local\""));
    assert!(lock.contains("\"registries\": {}"));
}

#[test]
fn install_rejects_invalid_registry_option() {
    let tempdir = tempfile::tempdir().expect("tempdir");
    let scenario = tempdir.path().join("scenario.duan");
    fs::write(&scenario, "scenario:\n  id: demo\n  package: demo\n").expect("scenario");

    let output = duan()
        .args([
            "install",
            &scenario.to_string_lossy(),
            "--registry",
            "broken",
        ])
        .output()
        .expect("duan install");

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("NAME=INDEX"));
}

#[test]
fn install_rejects_registry_without_index() {
    let tempdir = tempfile::tempdir().expect("tempdir");
    let scenario = tempdir.path().join("scenario.duan");
    fs::write(
        &scenario,
        r#"
scenario:
  id: demo
  package: demo
packages:
  - id: demo-motion
    version: "^0.1"
    registry: duan-private
"#,
    )
    .expect("scenario");

    let output = duan()
        .args(["install", &scenario.to_string_lossy()])
        .output()
        .expect("duan install");

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("has no index"));
}

#[test]
fn install_locked_rejects_changed_package_set() {
    let tempdir = tempfile::tempdir().expect("tempdir");
    let scenario = tempdir.path().join("scenario.duan");
    fs::write(
        &scenario,
        r#"
scenario:
  id: demo
  package: demo
packages:
  - id: demo-local
    path: ../local
"#,
    )
    .expect("scenario");
    let first = duan()
        .args(["install", &scenario.to_string_lossy()])
        .output()
        .expect("duan install");
    assert!(first.status.success());

    fs::write(
        &scenario,
        r#"
scenario:
  id: demo
  package: demo
packages:
  - id: demo-local
    path: ../local
  - id: demo-extra
    path: ../extra
"#,
    )
    .expect("scenario");
    let second = duan()
        .args(["install", &scenario.to_string_lossy(), "--locked"])
        .output()
        .expect("duan install --locked");

    assert!(!second.status.success());
    assert!(String::from_utf8_lossy(&second.stderr).contains("stale scenario lock"));
}
