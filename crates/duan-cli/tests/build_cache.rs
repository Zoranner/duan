use duan::scenario::{load_yaml_str, Manifest};
use duan_cli::build::{cache_key, BuildProfile};

fn manifest(version: &str, features: &str) -> Manifest {
    load_yaml_str(&format!(
        r#"
scenario:
  id: demo
  package: demo-scenario
packages:
  - id: demo-motion
    version: {version}
    registry: duan-private
    features: [{features}]
"#
    ))
    .expect("manifest")
}

fn key(manifest: &Manifest, profile: BuildProfile) -> String {
    cache_key(manifest, profile, "host", "rustc 1.98.0", Some("lock-v1"))
}

#[test]
fn key_is_stable_for_same_inputs() {
    let manifest = manifest("0.1.0", "\"fast\"");

    assert_eq!(
        key(&manifest, BuildProfile::Debug),
        key(&manifest, BuildProfile::Debug)
    );
}

#[test]
fn key_changes_with_package_version() {
    assert_ne!(
        key(&manifest("0.1.0", "\"fast\""), BuildProfile::Debug),
        key(&manifest("0.2.0", "\"fast\""), BuildProfile::Debug)
    );
}

#[test]
fn key_changes_with_feature_set() {
    assert_ne!(
        key(&manifest("0.1.0", "\"fast\""), BuildProfile::Debug),
        key(
            &manifest("0.1.0", "\"fast\", \"extra\""),
            BuildProfile::Debug
        )
    );
}

#[test]
fn key_changes_with_lock_contents() {
    let manifest = manifest("0.1.0", "\"fast\"");

    assert_ne!(
        cache_key(&manifest, BuildProfile::Debug, "host", "rustc 1.98.0", None),
        cache_key(
            &manifest,
            BuildProfile::Debug,
            "host",
            "rustc 1.98.0",
            Some("lock")
        )
    );
}

#[test]
fn key_changes_with_profile_target_and_toolchain() {
    let manifest = manifest("0.1.0", "\"fast\"");
    let base = key(&manifest, BuildProfile::Debug);

    assert_ne!(base, key(&manifest, BuildProfile::Release));
    assert_ne!(
        base,
        cache_key(
            &manifest,
            BuildProfile::Debug,
            "x86_64-pc-windows-msvc",
            "rustc 1.98.0",
            Some("lock-v1")
        )
    );
    assert_ne!(
        base,
        cache_key(
            &manifest,
            BuildProfile::Debug,
            "host",
            "rustc 1.99.0",
            Some("lock-v1")
        )
    );
}
