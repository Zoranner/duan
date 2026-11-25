//! 场景包安装
//!
//! 解析注册表包版本，下载 crate，写场景锁。

mod cargo;
mod error;

pub use cargo::CargoResolver;
pub use error::InstallError;

use std::collections::BTreeMap;
use std::path::Path;

use duan::scenario::{Manifest, ResolvedVersion, ScenarioLock};

#[derive(Clone, Debug, Default)]
pub struct InstallOptions {
    pub locked: bool,
    pub offline: bool,
    pub registry_overrides: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallPackage {
    pub id: String,
    pub requirement: String,
    pub registry: Option<String>,
    pub features: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstallRequest {
    pub registries: BTreeMap<String, String>,
    pub packages: Vec<InstallPackage>,
    pub offline: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledPackage {
    pub version: String,
    pub checksum: Option<String>,
}

pub trait PackageResolver {
    fn resolve(
        &self,
        request: &InstallRequest,
    ) -> Result<BTreeMap<String, InstalledPackage>, InstallError>;
}

pub fn install(
    scenario: &Path,
    manifest: &Manifest,
    options: &InstallOptions,
    resolver: &dyn PackageResolver,
) -> Result<ScenarioLock, InstallError> {
    let mut registries = read_scenario_registries(scenario)?;
    let existing = ScenarioLock::load(scenario)?;
    if let Some(lock) = &existing {
        for (name, index) in &lock.registries {
            registries
                .entry(name.clone())
                .or_insert_with(|| index.clone());
        }
    }
    registries.extend(options.registry_overrides.clone());

    if options.locked && existing.is_none() {
        return Err(InstallError::MissingLock {
            path: ScenarioLock::path(scenario),
        });
    }
    if options.locked {
        existing
            .as_ref()
            .expect("checked above")
            .validate(manifest)?;
    }

    let packages = install_packages(manifest, existing.as_ref(), options.locked)?;
    for package in &packages {
        if let Some(registry) = &package.registry {
            if !registries.contains_key(registry) {
                return Err(InstallError::MissingRegistryIndex {
                    registry: registry.clone(),
                });
            }
        }
    }
    let resolved = if packages.is_empty() {
        BTreeMap::new()
    } else {
        resolver.resolve(&InstallRequest {
            registries: registries.clone(),
            packages,
            offline: options.offline,
        })?
    };
    let resolved_versions = resolved
        .into_iter()
        .map(|(id, package)| {
            (
                id,
                ResolvedVersion {
                    version: package.version,
                    checksum: package.checksum,
                },
            )
        })
        .collect();
    let next = ScenarioLock::from_resolution(manifest, registries, &resolved_versions)?;
    next.validate(manifest)?;

    if let (true, Some(existing)) = (options.locked, existing) {
        compare_locked(&existing, &next)?;
    }

    Ok(next)
}

fn install_packages(
    manifest: &Manifest,
    lock: Option<&ScenarioLock>,
    locked: bool,
) -> Result<Vec<InstallPackage>, InstallError> {
    let mut packages = Vec::new();
    for package in &manifest.packages {
        if package.path.is_some() {
            continue;
        }
        let declared = package
            .version
            .clone()
            .ok_or_else(|| InstallError::MissingVersion {
                package: package.id.clone(),
            })?;
        let requirement = if locked {
            let lock = lock.expect("locked install requires a lock");
            let entry = lock
                .packages
                .iter()
                .find(|entry| entry.id == package.id)
                .ok_or_else(|| InstallError::MissingLockedPackage {
                    package: package.id.clone(),
                })?;
            let version =
                entry
                    .version
                    .clone()
                    .ok_or_else(|| InstallError::MissingLockedPackage {
                        package: package.id.clone(),
                    })?;
            format!("={version}")
        } else {
            declared
        };
        packages.push(InstallPackage {
            id: package.id.clone(),
            requirement,
            registry: package.registry.clone(),
            features: package.features.clone(),
        });
    }
    Ok(packages)
}

fn compare_locked(existing: &ScenarioLock, next: &ScenarioLock) -> Result<(), InstallError> {
    for package in &existing.packages {
        let Some(candidate) = next
            .packages
            .iter()
            .find(|candidate| candidate.id == package.id)
        else {
            continue;
        };
        if package.version != candidate.version {
            return Err(InstallError::LockedVersionChanged {
                package: package.id.clone(),
                locked: package.version.clone().unwrap_or_default(),
                resolved: candidate.version.clone().unwrap_or_default(),
            });
        }
        if let (Some(locked), Some(resolved)) = (&package.checksum, &candidate.checksum) {
            if locked != resolved {
                return Err(InstallError::ChecksumMismatch {
                    package: package.id.clone(),
                    locked: locked.clone(),
                    resolved: resolved.clone(),
                });
            }
        }
        if package.source != candidate.source {
            return Err(InstallError::SourceChanged {
                package: package.id.clone(),
                locked: package.source.clone(),
                resolved: candidate.source.clone(),
            });
        }
    }
    Ok(())
}

fn read_scenario_registries(scenario: &Path) -> Result<BTreeMap<String, String>, InstallError> {
    let path = scenario
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(".cargo")
        .join("config.toml");
    if !path.is_file() {
        return Ok(BTreeMap::new());
    }
    let source = std::fs::read_to_string(&path).map_err(|source| InstallError::Io {
        path: path.clone(),
        source,
    })?;
    let value: toml::Value =
        toml::from_str(&source).map_err(|source| InstallError::ParseConfig {
            path: path.clone(),
            source: Box::new(source),
        })?;
    let mut registries = BTreeMap::new();
    if let Some(table) = value.get("registries").and_then(toml::Value::as_table) {
        for (name, entry) in table {
            if let Some(index) = entry.get("index").and_then(toml::Value::as_str) {
                registries.insert(name.clone(), index.to_owned());
            }
        }
    }
    Ok(registries)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use duan::scenario::load_yaml_str;

    use super::*;

    const CHECKSUM: &str = "sha256:new";

    struct RecordingResolver {
        packages: BTreeMap<String, InstalledPackage>,
        seen: RefCell<Option<InstallRequest>>,
    }

    impl PackageResolver for RecordingResolver {
        fn resolve(
            &self,
            request: &InstallRequest,
        ) -> Result<BTreeMap<String, InstalledPackage>, InstallError> {
            *self.seen.borrow_mut() = Some(request.clone());
            Ok(self.packages.clone())
        }
    }

    fn registry_manifest(requirement: &str) -> Manifest {
        load_yaml_str(&format!(
            r#"
scenario:
  id: demo
  package: demo
packages:
  - id: demo-motion
    version: "{requirement}"
    registry: duan-private
"#
        ))
        .expect("manifest")
    }

    fn path_manifest() -> Manifest {
        load_yaml_str(
            r#"
scenario:
  id: demo
  package: demo
packages:
  - id: demo-local
    path: ../local
"#,
        )
        .expect("manifest")
    }

    fn resolver(version: &str) -> RecordingResolver {
        RecordingResolver {
            packages: BTreeMap::from([(
                "demo-motion".to_owned(),
                InstalledPackage {
                    version: version.to_owned(),
                    checksum: Some(CHECKSUM.to_owned()),
                },
            )]),
            seen: RefCell::new(None),
        }
    }

    fn options(locked: bool) -> InstallOptions {
        InstallOptions {
            locked,
            offline: false,
            registry_overrides: BTreeMap::from([(
                "duan-private".to_owned(),
                "sparse+https://registry.example.test/index/".to_owned(),
            )]),
        }
    }

    #[test]
    fn registry_packages_are_locked_at_resolved_versions() {
        let tempdir = tempfile::tempdir().expect("tempdir");
        let scenario = tempdir.path().join("scenario.duan");
        let manifest = registry_manifest("^0.1");
        let resolver = resolver("0.1.3");

        let lock = install(&scenario, &manifest, &options(false), &resolver).expect("install");

        assert_eq!(lock.version, 2);
        assert_eq!(lock.packages.len(), 1);
        assert_eq!(lock.packages[0].requirement.as_deref(), Some("^0.1"));
        assert_eq!(lock.packages[0].version.as_deref(), Some("0.1.3"));
        assert_eq!(lock.packages[0].source, "registry:duan-private");
        assert_eq!(lock.packages[0].checksum.as_deref(), Some(CHECKSUM));
    }

    #[test]
    fn path_only_scenarios_skip_the_resolver() {
        struct PanickingResolver;

        impl PackageResolver for PanickingResolver {
            fn resolve(
                &self,
                _request: &InstallRequest,
            ) -> Result<BTreeMap<String, InstalledPackage>, InstallError> {
                panic!("resolver must not run for path-only scenarios");
            }
        }

        let tempdir = tempfile::tempdir().expect("tempdir");
        let scenario = tempdir.path().join("scenario.duan");

        let lock = install(
            &scenario,
            &path_manifest(),
            &InstallOptions::default(),
            &PanickingResolver,
        )
        .expect("install");

        assert_eq!(lock.packages.len(), 1);
        assert_eq!(lock.packages[0].source, "path:../local");
        assert!(lock.packages[0].version.is_none());
    }

    #[test]
    fn locked_install_pins_exact_versions() {
        let tempdir = tempfile::tempdir().expect("tempdir");
        let scenario = tempdir.path().join("scenario.duan");
        let manifest = registry_manifest("^0.1");
        let existing = ScenarioLock::from_resolution(
            &manifest,
            BTreeMap::new(),
            &BTreeMap::from([(
                "demo-motion".to_owned(),
                duan::scenario::ResolvedVersion {
                    version: "0.1.0".to_owned(),
                    checksum: Some(CHECKSUM.to_owned()),
                },
            )]),
        )
        .expect("lock");
        existing.write(&scenario).expect("write lock");
        let resolver = resolver("0.1.0");
        let install_options = options(true);

        install(&scenario, &manifest, &install_options, &resolver).expect("locked install");

        let seen = (*resolver.seen.borrow()).clone().expect("resolver called");
        assert_eq!(seen.packages[0].requirement, "=0.1.0");
    }

    #[test]
    fn locked_install_rejects_changed_checksum() {
        let tempdir = tempfile::tempdir().expect("tempdir");
        let scenario = tempdir.path().join("scenario.duan");
        let manifest = registry_manifest("^0.1");
        ScenarioLock::from_resolution(
            &manifest,
            BTreeMap::new(),
            &BTreeMap::from([(
                "demo-motion".to_owned(),
                duan::scenario::ResolvedVersion {
                    version: "0.1.3".to_owned(),
                    checksum: Some("sha256:old".to_owned()),
                },
            )]),
        )
        .expect("lock")
        .write(&scenario)
        .expect("write lock");
        let resolver = resolver("0.1.3");
        let install_options = options(true);

        let error = install(&scenario, &manifest, &install_options, &resolver)
            .expect_err("checksum changed");

        assert!(error.to_string().contains("checksum"));
    }
}
