use std::path::PathBuf;

use duan::scenario::{load_yaml_str, ScenarioLock};

fn manifest_yaml(version: &str, features: &str) -> String {
    format!(
        r#"
scenario:
  id: demo
  package: demo-scenario
packages:
  - id: demo-motion
    version: {version}
    registry: duan-private
    features: [{features}]
  - id: demo-local
    path: ../local
"#
    )
}

fn scenario_dir(label: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("duan-lock-{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp scenario dir");
    dir
}

#[test]
fn lock_file_round_trips_next_to_scenario() {
    let dir = scenario_dir("roundtrip");
    let scenario_path = dir.join("scenario.duan");
    let yaml = manifest_yaml("0.1.0", "\"fast\"");
    let manifest = load_yaml_str(&yaml).expect("manifest");
    let lock = ScenarioLock::from_manifest(&manifest);

    lock.write(&scenario_path).expect("write lock");
    let loaded = ScenarioLock::load(&scenario_path)
        .expect("load lock")
        .expect("lock exists");

    assert_eq!(loaded, lock);
    loaded.validate(&manifest).expect("fresh lock validates");

    std::fs::remove_dir_all(&dir).expect("cleanup");
}

#[test]
fn missing_lock_file_returns_none() {
    let dir = scenario_dir("missing");
    let scenario_path = dir.join("scenario.duan");

    assert_eq!(ScenarioLock::load(&scenario_path).expect("load lock"), None);

    std::fs::remove_dir_all(&dir).expect("cleanup");
}

#[test]
fn stale_version_is_rejected() {
    let dir = scenario_dir("version");
    let scenario_path = dir.join("scenario.duan");
    let lock = ScenarioLock::from_manifest(
        &load_yaml_str(&manifest_yaml("0.1.0", "\"fast\"")).expect("manifest"),
    );
    lock.write(&scenario_path).expect("write lock");
    let changed = load_yaml_str(&manifest_yaml("0.2.0", "\"fast\"")).expect("manifest");

    assert!(lock.validate(&changed).is_err());

    std::fs::remove_dir_all(&dir).expect("cleanup");
}

#[test]
fn stale_feature_set_is_rejected() {
    let lock = ScenarioLock::from_manifest(
        &load_yaml_str(&manifest_yaml("0.1.0", "\"fast\"")).expect("manifest"),
    );
    let changed = load_yaml_str(&manifest_yaml("0.1.0", "\"fast\", \"extra\"")).expect("manifest");

    assert!(lock.validate(&changed).is_err());
}

#[test]
fn added_package_is_rejected() {
    let lock = ScenarioLock::from_manifest(
        &load_yaml_str(&manifest_yaml("0.1.0", "\"fast\"")).expect("manifest"),
    );
    let changed = load_yaml_str(&format!(
        "{}\n  - id: demo-extra\n    path: ../extra\n",
        manifest_yaml("0.1.0", "\"fast\"")
    ))
    .expect("manifest");

    assert!(lock.validate(&changed).is_err());
}
