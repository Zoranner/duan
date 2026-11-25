use std::collections::BTreeMap;
use std::path::PathBuf;

use duan::scenario::{load_yaml_str, ResolvedVersion, ScenarioLock};

const CHECKSUM: &str = "sha256:3b9f0c2e7a5d41c8b6e0f2a4d7c9e1b8a3f5d6c7e8b9a0f1c2d3e4b5a6c7d8e9";

fn manifest_yaml(requirement: &str, features: &str) -> String {
    format!(
        r#"
scenario:
  id: demo
  package: demo-scenario
packages:
  - id: demo-motion
    version: {requirement}
    registry: duan-private
    features: [{features}]
  - id: demo-local
    path: ../local
"#
    )
}

fn path_only_manifest_yaml(path: &str) -> String {
    format!(
        r#"
scenario:
  id: demo
  package: demo-scenario
packages:
  - id: demo-local
    path: {path}
"#
    )
}

fn resolved(version: &str) -> BTreeMap<String, ResolvedVersion> {
    BTreeMap::from([(
        "demo-motion".to_owned(),
        ResolvedVersion {
            version: version.to_owned(),
            checksum: Some(CHECKSUM.to_owned()),
        },
    )])
}

fn lock_for(requirement: &str, version: &str) -> ScenarioLock {
    let manifest = load_yaml_str(&manifest_yaml(requirement, "\"fast\"")).expect("manifest");
    ScenarioLock::from_resolution(&manifest, BTreeMap::new(), &resolved(version)).expect("lock")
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
    let manifest = load_yaml_str(&manifest_yaml("^0.1", "\"fast\"")).expect("manifest");
    let lock = lock_for("^0.1", "0.1.3");

    lock.write(&scenario_path).expect("write lock");
    let loaded = ScenarioLock::load(&scenario_path)
        .expect("load lock")
        .expect("lock exists");

    assert_eq!(loaded, lock);
    loaded.validate(&manifest).expect("fresh lock validates");

    std::fs::remove_dir_all(&dir).expect("cleanup");
}

#[test]
fn lock_uses_json_with_top_level_version() {
    let dir = scenario_dir("json");
    let scenario_path = dir.join("scenario.duan");
    lock_for("^0.1", "0.1.3")
        .write(&scenario_path)
        .expect("write lock");

    let text = std::fs::read_to_string(dir.join("duan.lock")).expect("read lock");
    assert!(text.starts_with("{\n  \"version\": 2"));
    assert!(text.contains("\"requirement\": \"^0.1\""));
    assert!(text.contains("\"version\": \"0.1.3\""));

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
fn exact_version_satisfies_requirement() {
    let manifest = load_yaml_str(&manifest_yaml("^0.1", "\"fast\"")).expect("manifest");

    lock_for("^0.1", "0.1.3")
        .validate(&manifest)
        .expect("0.1.3 satisfies ^0.1");
}

#[test]
fn version_outside_requirement_is_rejected() {
    let manifest = load_yaml_str(&manifest_yaml("^0.1", "\"fast\"")).expect("manifest");

    assert!(lock_for("^0.1", "0.2.0").validate(&manifest).is_err());
}

#[test]
fn changed_requirement_is_rejected() {
    let lock = lock_for("^0.1", "0.1.3");
    let changed = load_yaml_str(&manifest_yaml("^0.2", "\"fast\"")).expect("manifest");

    assert!(lock.validate(&changed).is_err());
}

#[test]
fn stale_feature_set_is_rejected() {
    let lock = lock_for("^0.1", "0.1.3");
    let changed = load_yaml_str(&manifest_yaml("^0.1", "\"fast\", \"extra\"")).expect("manifest");

    assert!(lock.validate(&changed).is_err());
}

#[test]
fn added_package_is_rejected() {
    let lock = lock_for("^0.1", "0.1.3");
    let changed = load_yaml_str(&format!(
        "{}\n  - id: demo-extra\n    path: ../extra\n",
        manifest_yaml("^0.1", "\"fast\"")
    ))
    .expect("manifest");

    assert!(lock.validate(&changed).is_err());
}

#[test]
fn removed_package_is_rejected() {
    let manifest = load_yaml_str(&manifest_yaml("^0.1", "\"fast\"")).expect("manifest");
    let lock = ScenarioLock::from_resolution(&manifest, BTreeMap::new(), &resolved("0.1.3"))
        .expect("lock");
    let changed = load_yaml_str(
        r#"
scenario:
  id: demo
  package: demo-scenario
packages:
  - id: demo-local
    path: ../local
"#,
    )
    .expect("manifest");

    assert!(lock.validate(&changed).is_err());
}

#[test]
fn path_package_mismatch_is_rejected() {
    let manifest = load_yaml_str(&path_only_manifest_yaml("../local")).expect("manifest");
    let lock =
        ScenarioLock::from_resolution(&manifest, BTreeMap::new(), &BTreeMap::new()).expect("lock");
    let changed = load_yaml_str(&path_only_manifest_yaml("../other")).expect("manifest");

    assert!(lock.validate(&changed).is_err());
}
