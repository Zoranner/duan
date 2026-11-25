use std::collections::BTreeMap;
use std::ffi::OsString;
use std::process::Command;

use semver::{Version, VersionReq};
use serde::Deserialize;

use crate::install::error::InstallError;
use crate::install::{InstallRequest, InstalledPackage, PackageResolver};

pub struct CargoResolver {
    cargo: OsString,
}

impl CargoResolver {
    pub fn new() -> Self {
        Self {
            cargo: OsString::from("cargo"),
        }
    }

    pub fn with_cargo(cargo: impl Into<OsString>) -> Self {
        Self {
            cargo: cargo.into(),
        }
    }
}

impl Default for CargoResolver {
    fn default() -> Self {
        Self::new()
    }
}

impl PackageResolver for CargoResolver {
    fn resolve(
        &self,
        request: &InstallRequest,
    ) -> Result<BTreeMap<String, InstalledPackage>, InstallError> {
        let dir = tempfile::Builder::new()
            .prefix("duan-install-")
            .tempdir()
            .map_err(|source| InstallError::Io {
                path: std::env::temp_dir(),
                source,
            })?;

        let manifest_path = dir.path().join("Cargo.toml");
        std::fs::write(&manifest_path, render_manifest(request)).map_err(|source| {
            InstallError::Io {
                path: manifest_path.clone(),
                source,
            }
        })?;

        let source_dir = dir.path().join("src");
        std::fs::create_dir_all(&source_dir).map_err(|source| InstallError::Io {
            path: source_dir.clone(),
            source,
        })?;
        let lib_path = source_dir.join("lib.rs");
        std::fs::write(&lib_path, "").map_err(|source| InstallError::Io {
            path: lib_path.clone(),
            source,
        })?;

        if !request.registries.is_empty() {
            let config_dir = dir.path().join(".cargo");
            std::fs::create_dir_all(&config_dir).map_err(|source| InstallError::Io {
                path: config_dir.clone(),
                source,
            })?;
            let config_path = config_dir.join("config.toml");
            std::fs::write(&config_path, render_config(&request.registries)).map_err(|source| {
                InstallError::Io {
                    path: config_path.clone(),
                    source,
                }
            })?;
        }

        let mut command = Command::new(&self.cargo);
        command.arg("fetch").current_dir(dir.path());
        if request.offline {
            command.arg("--offline");
        }
        let output = command
            .output()
            .map_err(|source| InstallError::CargoStart {
                dir: dir.path().to_path_buf(),
                source,
            })?;
        if !output.status.success() {
            return Err(InstallError::CargoFailed {
                dir: dir.path().to_path_buf(),
                status: output.status,
                stderr: String::from_utf8_lossy(&output.stderr).trim().to_owned(),
            });
        }

        let lock_path = dir.path().join("Cargo.lock");
        let lock = std::fs::read_to_string(&lock_path).map_err(|source| InstallError::Io {
            path: lock_path.clone(),
            source,
        })?;
        parse_lock(&lock, request)
    }
}

fn render_manifest(request: &InstallRequest) -> String {
    let mut output = String::from(
        "[package]\nname = \"duan-install-resolve\"\nversion = \"0.0.0\"\nedition = \"2021\"\n\n[dependencies]\n",
    );
    for package in &request.packages {
        let mut fields = vec![format!("version = {:?}", package.requirement)];
        if let Some(registry) = &package.registry {
            fields.push(format!("registry = {:?}", registry));
        }
        if !package.features.is_empty() {
            let features = package
                .features
                .iter()
                .map(|feature| format!("{:?}", feature))
                .collect::<Vec<_>>()
                .join(", ");
            fields.push(format!("features = [{}]", features));
        }
        output.push_str(&format!("{} = {{ {} }}\n", package.id, fields.join(", ")));
    }
    output
}

fn render_config(registries: &BTreeMap<String, String>) -> String {
    let mut output = String::new();
    for (name, index) in registries {
        output.push_str(&format!("[registries.{name}]\nindex = {index:?}\n\n"));
    }
    output
}

#[derive(Debug, Deserialize)]
struct CargoLock {
    #[serde(default)]
    package: Vec<CargoLockPackage>,
}

#[derive(Debug, Deserialize)]
struct CargoLockPackage {
    name: String,
    version: String,
    #[serde(default)]
    checksum: Option<String>,
}

fn parse_lock(
    source: &str,
    request: &InstallRequest,
) -> Result<BTreeMap<String, InstalledPackage>, InstallError> {
    let lock: CargoLock =
        toml::from_str(source).map_err(|source| InstallError::ParseCargoLock {
            source: Box::new(source),
        })?;
    let mut resolved = BTreeMap::new();

    for package in &request.packages {
        let requirement = VersionReq::parse(&package.requirement).map_err(|source| {
            InstallError::InvalidRequirement {
                package: package.id.clone(),
                requirement: package.requirement.clone(),
                source,
            }
        })?;
        let mut by_name = lock.package.iter().filter(|entry| entry.name == package.id);
        let Some(first) = by_name.next() else {
            return Err(InstallError::Unresolved {
                package: package.id.clone(),
            });
        };
        let candidates: Vec<_> = std::iter::once(first)
            .chain(by_name)
            .filter(|entry| {
                Version::parse(&entry.version)
                    .map(|version| requirement.matches(&version))
                    .unwrap_or(false)
            })
            .collect();
        let entry = match candidates.as_slice() {
            [] => {
                return Err(InstallError::VersionMismatch {
                    package: package.id.clone(),
                    actual: first.version.clone(),
                    requirement: package.requirement.clone(),
                })
            }
            [entry] => *entry,
            _ => {
                return Err(InstallError::AmbiguousResolution {
                    package: package.id.clone(),
                })
            }
        };
        resolved.insert(
            package.id.clone(),
            InstalledPackage {
                version: entry.version.clone(),
                checksum: entry.checksum.clone(),
            },
        );
    }

    Ok(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> InstallRequest {
        InstallRequest {
            registries: BTreeMap::new(),
            packages: vec![crate::install::InstallPackage {
                id: "demo-motion".to_owned(),
                requirement: "^0.1".to_owned(),
                registry: None,
                features: Vec::new(),
            }],
            offline: false,
        }
    }

    #[test]
    fn renders_manifest_with_registry() {
        let mut request = request();
        request.packages[0].registry = Some("duan-private".to_owned());

        let manifest = render_manifest(&request);

        assert!(
            manifest.contains("demo-motion = { version = \"^0.1\", registry = \"duan-private\" }")
        );
    }

    #[test]
    fn renders_manifest_with_features() {
        let mut request = request();
        request.packages[0].features = vec!["fast".to_owned()];

        let manifest = render_manifest(&request);

        assert!(manifest.contains("features = [\"fast\"]"));
    }

    #[test]
    fn parses_version_and_checksum() {
        let source = r#"
version = 4

[[package]]
name = "demo-motion"
version = "0.1.3"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "abc123"
"#;

        let resolved = parse_lock(source, &request()).expect("parse");

        assert_eq!(resolved["demo-motion"].version, "0.1.3");
        assert_eq!(resolved["demo-motion"].checksum.as_deref(), Some("abc123"));
    }

    #[test]
    fn rejects_version_outside_requirement() {
        let source = r#"
version = 4

[[package]]
name = "demo-motion"
version = "0.2.0"
checksum = "abc123"
"#;

        let error = parse_lock(source, &request()).expect_err("version mismatch");

        assert!(error.to_string().contains("demo-motion"));
    }
}
