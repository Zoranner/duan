//! 场景锁文件
//!
//! 记录场景声明的包集合、版本、来源和特性，构建前用来拒绝过期包集合。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::scenario::{Manifest, PackageDependency};

/// 锁文件名
pub const LOCK_FILE_NAME: &str = "duan.lock";
/// 锁文件格式版本
pub const LOCK_VERSION: u32 = 1;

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
        source: serde_yaml::Error,
    },

    #[error("failed to serialize scenario lock: {0}")]
    Serialize(#[from] serde_yaml::Error),

    #[error("stale scenario lock: {detail}")]
    Stale { detail: String },
}

/// 场景锁
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScenarioLock {
    pub version: u32,
    pub packages: Vec<LockedPackage>,
    #[serde(default)]
    pub runner: Option<LockedRunner>,
}

/// 锁定包
///
/// 路径包没有版本，因此 `version` 是可选的。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LockedPackage {
    pub id: String,
    #[serde(default)]
    pub version: Option<String>,
    pub source: String,
    #[serde(default)]
    pub checksum: Option<String>,
    #[serde(default)]
    pub features: Vec<String>,
    #[serde(default)]
    pub cache_version: Option<String>,
}

/// 锁定运行器
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LockedRunner {
    pub name: String,
    #[serde(default)]
    pub version: Option<String>,
}

impl ScenarioLock {
    /// 从场景清单生成锁
    pub fn from_manifest(manifest: &Manifest) -> Self {
        let mut packages: Vec<_> = manifest
            .packages
            .iter()
            .map(LockedPackage::from_dependency)
            .collect();
        packages.sort_by(|left, right| left.id.cmp(&right.id));
        Self {
            version: LOCK_VERSION,
            packages,
            runner: None,
        }
    }

    /// 校验锁与当前清单一致
    pub fn validate(&self, manifest: &Manifest) -> Result<(), LockError> {
        if self.version != LOCK_VERSION {
            return Err(LockError::Stale {
                detail: format!(
                    "unsupported lock version {}; expected {LOCK_VERSION}",
                    self.version
                ),
            });
        }
        let expected = Self::from_manifest(manifest);
        if self.packages != expected.packages {
            return Err(LockError::Stale {
                detail: "package set, versions, sources or features changed".to_owned(),
            });
        }
        Ok(())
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
        let lock = serde_yaml::from_str(&source).map_err(|source| LockError::Parse {
            path: path.clone(),
            source,
        })?;
        Ok(Some(lock))
    }

    /// 写入场景同目录的锁文件
    pub fn write(&self, scenario_path: &Path) -> Result<(), LockError> {
        let path = Self::path(scenario_path);
        let source = serde_yaml::to_string(self)?;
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

impl LockedPackage {
    fn from_dependency(package: &PackageDependency) -> Self {
        let source = if let Some(path) = &package.path {
            format!("path:{path}")
        } else if let Some(registry) = &package.registry {
            format!("registry:{registry}")
        } else {
            "registry:default".to_owned()
        };
        let mut features = package.features.clone();
        features.sort();
        Self {
            id: package.id.clone(),
            version: package.version.clone(),
            source,
            checksum: None,
            features,
            cache_version: None,
        }
    }
}
