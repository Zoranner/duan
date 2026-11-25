//! 场景锁文件
//!
//! 清单声明版本要求，锁记录解析后的精确版本和校验和。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::scenario::{Manifest, PackageDependency};

/// 锁文件名
pub const LOCK_FILE_NAME: &str = "duan.lock";
/// 锁文件格式版本
pub const LOCK_VERSION: u32 = 2;

#[derive(Debug, Error)]
pub enum LockError {
    #[error("failed to read scenario lock `{path}`: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("failed to parse scenario lock `{path}`: {source}")]
    Parse {
        path: PathBuf,
        #[source]
        source: serde_json::Error,
    },

    #[error("failed to serialize scenario lock: {0}")]
    Serialize(#[from] serde_json::Error),

    #[error("stale scenario lock: {detail}")]
    Stale { detail: String },

    #[error("package `{package}` has invalid version `{version}`: {source}")]
    InvalidVersion {
        package: String,
        version: String,
        #[source]
        source: semver::Error,
    },

    #[error("package `{package}` has invalid version requirement `{requirement}`: {source}")]
    InvalidRequirement {
        package: String,
        requirement: String,
        #[source]
        source: semver::Error,
    },

    #[error("package `{package}` has no resolved version")]
    Unresolved { package: String },
}

/// 场景锁
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScenarioLock {
    pub version: u32,
    #[serde(default)]
    pub registries: BTreeMap<String, String>,
    pub packages: Vec<LockedPackage>,
}

/// 锁定包
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LockedPackage {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub requirement: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    pub source: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checksum: Option<String>,
    #[serde(default)]
    pub features: Vec<String>,
}

/// 解析器返回的精确版本
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedVersion {
    pub version: String,
    pub checksum: Option<String>,
}

impl ScenarioLock {
    pub fn from_resolution(
        manifest: &Manifest,
        registries: BTreeMap<String, String>,
        resolved: &BTreeMap<String, ResolvedVersion>,
    ) -> Result<Self, LockError> {
        let mut packages = Vec::with_capacity(manifest.packages.len());
        for package in &manifest.packages {
            packages.push(lock_package(package, resolved)?);
        }
        packages.sort_by(|left, right| left.id.cmp(&right.id));
        Ok(Self {
            version: LOCK_VERSION,
            registries,
            packages,
        })
    }

    pub fn validate(&self, manifest: &Manifest) -> Result<(), LockError> {
        if self.version != LOCK_VERSION {
            return Err(LockError::Stale {
                detail: format!(
                    "unsupported lock version {}; expected {LOCK_VERSION}",
                    self.version
                ),
            });
        }

        let mut expected: Vec<&str> = manifest
            .packages
            .iter()
            .map(|package| package.id.as_str())
            .collect();
        expected.sort_unstable();
        let mut actual: Vec<&str> = self
            .packages
            .iter()
            .map(|package| package.id.as_str())
            .collect();
        actual.sort_unstable();
        if expected != actual {
            return Err(LockError::Stale {
                detail: format!(
                    "package set changed; manifest has [{}], lock has [{}]",
                    expected.join(", "),
                    actual.join(", ")
                ),
            });
        }

        for locked in &self.packages {
            let declared = manifest
                .packages
                .iter()
                .find(|package| package.id == locked.id)
                .expect("package sets were compared");
            validate_package(locked, declared)?;
        }
        Ok(())
    }

    pub fn resolved_versions(&self) -> BTreeMap<String, String> {
        self.packages
            .iter()
            .filter_map(|package| {
                package
                    .version
                    .as_ref()
                    .map(|version| (package.id.clone(), version.clone()))
            })
            .collect()
    }

    /// 读取场景同目录的锁文件；不存在时返回 `None`
    pub fn load(scenario_path: &Path) -> Result<Option<Self>, LockError> {
        let path = Self::path(scenario_path);
        if !path.is_file() {
            return Ok(None);
        }
        let source = std::fs::read_to_string(&path).map_err(|source| LockError::Io {
            path: path.clone(),
            source,
        })?;
        let lock = serde_json::from_str(&source).map_err(|source| LockError::Parse {
            path: path.clone(),
            source,
        })?;
        Ok(Some(lock))
    }

    /// 写入场景同目录的锁文件
    pub fn write(&self, scenario_path: &Path) -> Result<(), LockError> {
        let path = Self::path(scenario_path);
        let mut source = serde_json::to_string_pretty(self)?;
        source.push('\n');
        std::fs::write(&path, source).map_err(|source| LockError::Io { path, source })
    }

    /// 场景锁文件路径
    pub fn path(scenario_path: &Path) -> PathBuf {
        scenario_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join(LOCK_FILE_NAME)
    }
}

fn lock_package(
    package: &PackageDependency,
    resolved: &BTreeMap<String, ResolvedVersion>,
) -> Result<LockedPackage, LockError> {
    let mut features = package.features.clone();
    features.sort();

    if let Some(path) = &package.path {
        return Ok(LockedPackage {
            id: package.id.clone(),
            requirement: None,
            version: None,
            source: format!("path:{path}"),
            checksum: None,
            features,
        });
    }

    let requirement = package.version.clone().ok_or_else(|| LockError::Stale {
        detail: format!("package `{}` has neither path nor version", package.id),
    })?;
    let resolved = resolved
        .get(&package.id)
        .ok_or_else(|| LockError::Unresolved {
            package: package.id.clone(),
        })?;
    let registry = package
        .registry
        .clone()
        .unwrap_or_else(|| "default".to_owned());

    Ok(LockedPackage {
        id: package.id.clone(),
        requirement: Some(requirement),
        version: Some(resolved.version.clone()),
        source: format!("registry:{registry}"),
        checksum: resolved.checksum.clone(),
        features,
    })
}

fn validate_package(locked: &LockedPackage, declared: &PackageDependency) -> Result<(), LockError> {
    let mut locked_features = locked.features.clone();
    locked_features.sort();
    let mut declared_features = declared.features.clone();
    declared_features.sort();
    if locked_features != declared_features {
        return Err(LockError::Stale {
            detail: format!("package `{}` features changed", declared.id),
        });
    }

    match (&declared.path, locked.path()) {
        (Some(path), Some(locked_path)) => {
            if path != locked_path {
                return Err(LockError::Stale {
                    detail: format!("package `{}` path changed", declared.id),
                });
            }
            Ok(())
        }
        (None, None) => validate_registry_package(locked, declared),
        _ => Err(LockError::Stale {
            detail: format!(
                "package `{}` changed between path and registry",
                declared.id
            ),
        }),
    }
}

fn validate_registry_package(
    locked: &LockedPackage,
    declared: &PackageDependency,
) -> Result<(), LockError> {
    let requirement = declared
        .version
        .as_deref()
        .ok_or_else(|| LockError::Stale {
            detail: format!("package `{}` has no version requirement", declared.id),
        })?;
    if locked.requirement.as_deref() != Some(requirement) {
        return Err(LockError::Stale {
            detail: format!(
                "package `{}` requirement changed from `{}` to `{requirement}`",
                declared.id,
                locked.requirement.as_deref().unwrap_or("")
            ),
        });
    }

    let version_text = locked.version.as_deref().ok_or_else(|| LockError::Stale {
        detail: format!("package `{}` has no locked version", declared.id),
    })?;
    let version = Version::parse(version_text).map_err(|source| LockError::InvalidVersion {
        package: declared.id.clone(),
        version: version_text.to_owned(),
        source,
    })?;
    let requirement =
        VersionReq::parse(requirement).map_err(|source| LockError::InvalidRequirement {
            package: declared.id.clone(),
            requirement: requirement.to_owned(),
            source,
        })?;
    if !requirement.matches(&version) {
        return Err(LockError::Stale {
            detail: format!(
                "package `{}` locked at {version} does not satisfy {requirement}",
                declared.id
            ),
        });
    }
    if locked.checksum.as_deref().is_none_or(str::is_empty) {
        return Err(LockError::Stale {
            detail: format!("package `{}` has no checksum", declared.id),
        });
    }
    Ok(())
}

impl LockedPackage {
    pub fn registry_name(&self) -> Option<&str> {
        self.source.strip_prefix("registry:")
    }

    pub fn path(&self) -> Option<&str> {
        self.source.strip_prefix("path:")
    }
}
