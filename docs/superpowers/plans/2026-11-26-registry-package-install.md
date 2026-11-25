# DUAN 注册表包安装实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 让已发布的 DUAN 包能被场景引用，安装结果写入可复现的场景锁，生成器按锁定版本构建。

**Architecture:** 场景清单继续声明版本要求，`duan install` 借助 Cargo 解析并下载注册表包，把精确版本和 checksum 写入 `duan.lock`。`duan generate` 只读锁，不访问网络，不写锁。安装缓存和 `duan.json` 属于第二期，不在本计划内。

**Tech Stack:** Rust 2021、Cargo、serde_json、semver、toml、tempfile、clap、PowerShell。

**Spec:** `docs/superpowers/specs/2026-11-26-registry-package-install-design.md`

## Global Constraints

- 锁文件名保持 `duan.lock`，内容为 JSON，顶层 `version` 为 2
- 清单里的 `version` 是版本要求，锁里的 `packages[].version` 是精确版本
- 只有 `duan install` 写锁，`duan generate` 不写锁
- `duan generate` 不访问网络
- 默认验证门禁不访问网络，注册表解析只在手动集成时验证
- 0.1 阶段不保留 v1 锁读取路径，示例锁直接重新生成
- 包 id 就是 Cargo 包名，安装请求按 id 原文生成依赖项
- 提交信息中文，不使用顿号，标题不超过 40 字符，标题不写包名
- 每个任务结束时运行 `cargo fmt --all` 和 `cargo clippy -p duan-cli --all-targets --all-features -- -D warnings`

---

## File Map

```text
crates/duan/src/scenario/lock.rs            锁 v2 模型与校验
crates/duan/src/scenario/mod.rs             导出锁类型
crates/duan/Cargo.toml                      增加 semver 和 serde_json
crates/duan/tests/scenario_lock.rs          锁的往返和过期校验
crates/duan-cli/src/install/mod.rs          安装编排与解析器接口
crates/duan-cli/src/install/cargo.rs        Cargo 后端
crates/duan-cli/src/install/error.rs        安装错误
crates/duan-cli/src/lib.rs                  声明 install 模块
crates/duan-cli/src/commands.rs             新命令和锁校验
crates/duan-cli/src/error.rs                CLI 错误
crates/duan-cli/Cargo.toml                  serde、toml、tempfile、semver
crates/duan-cli/tests/install.rs            install 命令集成测试
crates/duan-cli/tests/cli_smoke.rs          锁夹具改为 v2
crates/duan-cli/tests/generated_runner.rs   BuildPlan 新签名
examples/scenarios/*/duan.lock              重新生成为 v2
```

---

### Task 1: 场景锁 v2 与安装命令

**Files:**
- Modify: `crates/duan/src/scenario/lock.rs`
- Modify: `crates/duan/src/scenario/mod.rs`
- Modify: `crates/duan/Cargo.toml`
- Modify: `crates/duan/tests/scenario_lock.rs`
- Create: `crates/duan-cli/src/install/mod.rs`
- Create: `crates/duan-cli/src/install/cargo.rs`
- Create: `crates/duan-cli/src/install/error.rs`
- Modify: `crates/duan-cli/src/lib.rs`
- Modify: `crates/duan-cli/src/commands.rs`
- Modify: `crates/duan-cli/src/error.rs`
- Modify: `crates/duan-cli/Cargo.toml`
- Create: `crates/duan-cli/tests/install.rs`
- Modify: `crates/duan-cli/tests/cli_smoke.rs`

**Interfaces:**
- Produces: `duan::scenario::ScenarioLock`，字段 `version: u32`、`registries: BTreeMap<String, String>`、`packages: Vec<LockedPackage>`
- Produces: `ScenarioLock::from_resolution(&Manifest, BTreeMap<String, String>, &BTreeMap<String, ResolvedVersion>) -> Result<Self, LockError>`
- Produces: `ScenarioLock::validate(&Manifest) -> Result<(), LockError>`、`resolved_versions() -> BTreeMap<String, String>`
- Produces: `duan_cli::install::PackageResolver`、`CargoResolver`、`InstallOptions`
- Consumes: `duan::scenario::{Manifest, PackageDependency}`

- [ ] **Step 1: 重写锁测试，先让它失败**

把 `crates/duan/tests/scenario_lock.rs` 整体替换为下面的内容。它会引用尚不存在的 `ResolvedVersion` 和 `from_resolution`。

```rust
use std::collections::BTreeMap;
use std::path::PathBuf;

use duan::scenario::{load_yaml_str, ResolvedVersion, ScenarioLock};

const CHECKSUM: &str =
    "sha256:3b9f0c2e7a5d41c8b6e0f2a4d7c9e1b8a3f5d6c7e8b9a0f1c2d3e4b5a6c7d8e9";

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
    lock_for("^0.1", "0.1.3").write(&scenario_path).expect("write lock");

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
    let lock = ScenarioLock::from_resolution(&manifest, BTreeMap::new(), &BTreeMap::new())
        .expect("lock");
    let changed = load_yaml_str(&path_only_manifest_yaml("../other")).expect("manifest");

    assert!(lock.validate(&changed).is_err());
}
```

- [ ] **Step 2: 运行测试，确认失败**

Run: `cargo test -p duan --test scenario_lock`
Expected: 编译失败，提示 `ResolvedVersion` 不存在

- [ ] **Step 3: 重写锁实现**

把 `crates/duan/src/scenario/lock.rs` 整体替换为：

```rust
//! 场景锁文件
//!
//! 清单声明版本要求，锁记录解析后的精确版本和校验和。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use semver::{Version, VersionReq};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::scenario::{Manifest, PackageDependency};

pub const LOCK_FILE_NAME: &str = "duan.lock";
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScenarioLock {
    pub version: u32,
    #[serde(default)]
    pub registries: BTreeMap<String, String>,
    pub packages: Vec<LockedPackage>,
}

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

    pub fn write(&self, scenario_path: &Path) -> Result<(), LockError> {
        let path = Self::path(scenario_path);
        let mut source = serde_json::to_string_pretty(self)?;
        source.push('\n');
        std::fs::write(&path, source).map_err(|source| LockError::Io { path, source })
    }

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
    let resolved = resolved.get(&package.id).ok_or_else(|| LockError::Unresolved {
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

fn validate_package(
    locked: &LockedPackage,
    declared: &PackageDependency,
) -> Result<(), LockError> {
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
            detail: format!("package `{}` changed between path and registry", declared.id),
        }),
    }
}

fn validate_registry_package(
    locked: &LockedPackage,
    declared: &PackageDependency,
) -> Result<(), LockError> {
    let requirement = declared.version.as_deref().ok_or_else(|| LockError::Stale {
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
    let requirement = VersionReq::parse(requirement).map_err(|source| {
        LockError::InvalidRequirement {
            package: declared.id.clone(),
            requirement: requirement.to_owned(),
            source,
        }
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
```

- [ ] **Step 4: 更新导出和依赖**

`crates/duan/src/scenario/mod.rs` 的导出改为：

```rust
pub use lock::{
    LockError, LockedPackage, ResolvedVersion, ScenarioLock, LOCK_FILE_NAME, LOCK_VERSION,
};
```

`crates/duan/Cargo.toml` 增加：

```toml
semver = { version = "1", optional = true }
```

feature 改为：

```toml
scenario = ["dep:serde", "dep:serde_json", "dep:serde_yaml", "dep:semver", "dep:thiserror"]
```

- [ ] **Step 5: 运行锁测试**

Run: `cargo test -p duan --test scenario_lock`
Expected: 10 个测试全部通过

- [ ] **Step 6: 写安装编排的失败测试**

在 `crates/duan-cli/src/install/mod.rs` 底部追加测试模块。先只定义 `install`、`InstallOptions`、`PackageResolver` 等接口的用法，实现留到下一步。

```rust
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

        let error =
            install(&scenario, &manifest, &install_options, &resolver).expect_err("checksum changed");

        assert!(error.to_string().contains("checksum"));
    }
}
```

- [ ] **Step 7: 运行测试，确认失败**

Run: `cargo test -p duan-cli --lib install::tests`
Expected: 编译失败，提示 `install` 模块不存在

- [ ] **Step 8: 实现安装编排**

创建 `crates/duan-cli/src/install/error.rs`：

```rust
use std::path::PathBuf;

use thiserror::Error;

use duan::scenario::LockError;

#[derive(Debug, Error)]
pub enum InstallError {
    #[error("failed to access `{path}`: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("failed to parse cargo config `{path}`: {source}")]
    ParseConfig {
        path: PathBuf,
        #[source]
        source: toml::de::Error,
    },

    #[error("failed to start cargo in `{dir}`: {source}")]
    CargoStart {
        dir: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("cargo failed in `{dir}` with {status}: {stderr}")]
    CargoFailed {
        dir: PathBuf,
        status: std::process::ExitStatus,
        stderr: String,
    },

    #[error("failed to parse resolved Cargo.lock: {0}")]
    ParseCargoLock(#[from] toml::de::Error),

    #[error("package `{package}` was not resolved by cargo")]
    Unresolved { package: String },

    #[error("package `{package}` resolved more than once")]
    AmbiguousResolution { package: String },

    #[error("package `{package}` resolved to {actual}, which does not satisfy {requirement}")]
    VersionMismatch {
        package: String,
        actual: String,
        requirement: String,
    },

    #[error("package `{package}` checksum changed: lock has {locked}, registry has {resolved}")]
    ChecksumMismatch {
        package: String,
        locked: String,
        resolved: String,
    },

    #[error("package `{package}` locked at {locked}, registry resolved {resolved}")]
    LockedVersionChanged {
        package: String,
        locked: String,
        resolved: String,
    },

    #[error("package `{package}` source changed from {locked} to {resolved}")]
    SourceChanged {
        package: String,
        locked: String,
        resolved: String,
    },

    #[error("package `{package}` has invalid version requirement `{requirement}`: {source}")]
    InvalidRequirement {
        package: String,
        requirement: String,
        #[source]
        source: semver::Error,
    },

    #[error(
        "scenario lock `{}` is missing; run `duan install` without `--locked` first",
        path.display()
    )]
    MissingLock { path: PathBuf },

    #[error("package `{package}` is missing from the scenario lock")]
    MissingLockedPackage { package: String },

    #[error("package `{package}` has no version requirement; add one or use a path package")]
    MissingVersion { package: String },

    #[error(
        "registry `{registry}` has no index; add it to the scenario .cargo/config.toml or pass --registry {registry}=<index>"
    )]
    MissingRegistryIndex { registry: String },

    #[error(transparent)]
    Lock(#[from] LockError),
}
```

创建 `crates/duan-cli/src/install/mod.rs`：

```rust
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
            let version = entry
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

fn read_scenario_registries(
    scenario: &Path,
) -> Result<BTreeMap<String, String>, InstallError> {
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
    let value: toml::Value = toml::from_str(&source).map_err(|source| InstallError::ParseConfig {
        path: path.clone(),
        source,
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
```

- [ ] **Step 9: 实现 Cargo 后端**

创建 `crates/duan-cli/src/install/cargo.rs`：

```rust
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
        let output = command.output().map_err(|source| InstallError::CargoStart {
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
    let lock: CargoLock = toml::from_str(source)?;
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

        assert!(manifest.contains("demo-motion = { version = \"^0.1\", registry = \"duan-private\" }"));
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
```

- [ ] **Step 10: 声明模块并补依赖**

`crates/duan-cli/src/lib.rs` 改为：

```rust
pub mod build;
pub mod commands;
mod error;
pub mod install;
```

`crates/duan-cli/Cargo.toml` 的 `[dependencies]` 增加：

```toml
semver = "1"
serde = { version = "1", features = ["derive"] }
tempfile = "3"
toml = "0.8"
```

同时删掉 `[dev-dependencies]` 里的 `tempfile = "3"`，因为依赖区已经提供。

- [ ] **Step 11: 接上 CLI 命令**

`crates/duan-cli/src/error.rs` 增加：

```rust
    #[error("invalid registry option `{value}`; expected NAME=INDEX")]
    InvalidRegistryOption { value: String },

    #[error("scenario lock `{}` is missing; run `duan install` first", path.display())]
    MissingInstallLock { path: PathBuf },

    #[error("failed to install packages for scenario `{}`: {source}", scenario.display())]
    InstallScenario {
        scenario: PathBuf,
        source: Box<crate::install::InstallError>,
    },
```

`crates/duan-cli/src/commands.rs` 增加命令和参数：

```rust
#[derive(Debug, Subcommand)]
enum Commands {
    Validate(ScenarioPath),
    Install(InstallArgs),
    Generate(GenerateArgs),
    Build(BuildArgs),
    Run(RunArgs),
    Inspect(PackageInspectArgs),
    Deliver(DeliverArgs),
}

#[derive(Debug, Args)]
struct InstallArgs {
    scenario: PathBuf,

    #[arg(long)]
    locked: bool,

    #[arg(long)]
    offline: bool,

    #[arg(long = "registry", value_name = "NAME=INDEX")]
    registries: Vec<String>,
}
```

`run` 的 match 增加：

```rust
        Some(Commands::Install(args)) => run_install(args),
```

新增函数：

```rust
fn run_install(args: InstallArgs) -> Result<()> {
    let manifest = load_scenario(&args.scenario)?;
    let options = install::InstallOptions {
        locked: args.locked,
        offline: args.offline,
        registry_overrides: parse_registry_overrides(&args.registries)?,
    };
    let lock = install::install(
        &args.scenario,
        &manifest,
        &options,
        &install::CargoResolver::new(),
    )
    .map_err(|source| CliError::InstallScenario {
        scenario: args.scenario.clone(),
        source: Box::new(source),
    })?;
    lock.write(&args.scenario)?;
    println!("installed: {} packages", lock.packages.len());
    println!("lock: {}", ScenarioLock::path(&args.scenario).display());
    Ok(())
}

fn parse_registry_overrides(values: &[String]) -> Result<BTreeMap<String, String>> {
    let mut overrides = BTreeMap::new();
    for value in values {
        let Some((name, index)) = value.split_once('=') else {
            return Err(CliError::InvalidRegistryOption { value: value.clone() });
        };
        let name = name.trim();
        let index = index.trim();
        if name.is_empty() || index.is_empty() {
            return Err(CliError::InvalidRegistryOption { value: value.clone() });
        }
        overrides.insert(name.to_owned(), index.to_owned());
    }
    Ok(overrides)
}
```

导入改为：

```rust
use crate::install;
```

- [ ] **Step 12: 调整生成和锁校验**

`validate_scenario_lock` 改为返回 `Option<ScenarioLock>`：

```rust
fn validate_scenario_lock(
    scenario: &Path,
    manifest: &Manifest,
) -> Result<Option<ScenarioLock>> {
    match ScenarioLock::load(scenario)? {
        Some(lock) => {
            lock.validate(manifest)?;
            Ok(Some(lock))
        }
        None if manifest
            .packages
            .iter()
            .any(|package| package.path.is_none()) =>
        {
            Err(CliError::MissingInstallLock {
                path: ScenarioLock::path(scenario),
            })
        }
        None => Ok(None),
    }
}

fn ensure_scenario_lock(scenario: &Path, manifest: &Manifest) -> Result<()> {
    validate_scenario_lock(scenario, manifest).map(|_| ())
}
```

`run_generate` 删除这一行：

```rust
    ScenarioLock::from_manifest(&manifest).write(&args.scenario)?;
```

并在开头加：

```rust
    ensure_scenario_lock(&args.scenario, &manifest)?;
```

`run_build`、`run_generated_runner`、`run_deliver` 里的 `validate_scenario_lock(...)?;` 改为 `ensure_scenario_lock(...)?;`。

- [ ] **Step 13: 写 install 命令集成测试**

创建 `crates/duan-cli/tests/install.rs`：

```rust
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
```

- [ ] **Step 14: 更新现有 CLI 测试夹具**

`crates/duan-cli/tests/cli_smoke.rs` 按下面逐处修改：

1. `runner_generate_writes_scenario_lock` 改名为 `runner_generate_does_not_write_scenario_lock`，去掉读取锁的断言，改为：

```rust
    assert!(output.status.success());
    assert!(!tempdir.path().join("duan.lock").exists());
```

2. `build_rejects_stale_scenario_lock` 在写清单 0.1.0 之后补上锁：

```rust
    fs::write(
        tempdir.path().join("duan.lock"),
        r#"{
  "version": 2,
  "registries": {
    "duan-private": "sparse+https://registry.example.test/index/"
  },
  "packages": [
    {
      "id": "tiny-motion",
      "requirement": "0.1.0",
      "version": "0.1.0",
      "source": "registry:duan-private",
      "checksum": "sha256:test"
    }
  ]
}"#,
    )
    .expect("write lock");
```

3. `run_requires_generated_runner_manifest` 在写清单后补同样的锁。清单里 `version: 0.1.0`，锁里的 `requirement` 也写 `0.1.0`。

4. `deliver_packages_complete_bundle` 在 `let runner_dir = ...` 之前加一次安装：

```rust
    let install = duan()
        .args(["install", &scenario.to_string_lossy()])
        .output()
        .expect("run duan install");
    assert!(
        install.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&install.stderr)
    );
```

5. `deliver_copies_runner_scenario_and_writes_readme` 的空锁改为：

```rust
        r#"{
  "version": 2,
  "registries": {},
  "packages": []
}"#,
```

6. `deliver_rejects_stale_scenario_lock` 的锁改为 v2 JSON：

```rust
        r#"{
  "version": 2,
  "registries": {
    "duan-private": "sparse+https://registry.example.test/index/"
  },
  "packages": [
    {
      "id": "tiny-motion",
      "requirement": "0.2.0",
      "version": "0.2.0",
      "source": "registry:duan-private",
      "checksum": "sha256:test"
    }
  ]
}"#,
```

- [ ] **Step 15: 运行 CLI 测试**

Run: `cargo test -p duan-cli --test install --test cli_smoke`
Expected: 全部通过

- [ ] **Step 16: 重新生成示例锁**

Run:

```powershell
cargo run -q -p duan-cli -- install examples/scenarios/free-fall/scenario.duan
cargo run -q -p duan-cli -- install examples/scenarios/naval-combat/scenario.duan
```

Expected: 两个 `duan.lock` 变成 JSON v2，内容只包含 path 条目

- [ ] **Step 17: 跑门禁**

Run:

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-targets --all-features
./scripts/verify-examples.ps1
```

Expected: 全部通过

- [ ] **Step 18: 提交**

```powershell
git add -- crates/duan/src/scenario/lock.rs crates/duan/src/scenario/mod.rs crates/duan/Cargo.toml crates/duan/tests/scenario_lock.rs crates/duan-cli/src/install crates/duan-cli/src/lib.rs crates/duan-cli/src/commands.rs crates/duan-cli/src/error.rs crates/duan-cli/Cargo.toml crates/duan-cli/tests/install.rs crates/duan-cli/tests/cli_smoke.rs Cargo.lock examples/scenarios/free-fall/duan.lock examples/scenarios/naval-combat/duan.lock
git commit -m "增加注册表包安装命令" -m @'
- 场景锁升级为 v2，记录版本要求和精确版本
- duan install 借助 cargo 解析注册表包并写入锁
- generate 不再写锁，只校验现有锁
'@
```

---

### Task 2: 生成器使用锁定版本

**Files:**
- Modify: `crates/duan-cli/src/build/mod.rs`
- Modify: `crates/duan-cli/src/build/runner_project.rs`
- Modify: `crates/duan-cli/src/commands.rs`
- Modify: `crates/duan-cli/src/error.rs`
- Modify: `crates/duan-cli/tests/generated_runner.rs`
- Modify: `crates/duan-cli/tests/cli_smoke.rs`

**Interfaces:**
- Consumes: `ScenarioLock::resolved_versions() -> BTreeMap<String, String>`
- Produces: `BuildPlan::from_manifest(&Manifest, impl Into<PathBuf>, Option<BuildRegistry>, &BTreeMap<String, String>)`

- [ ] **Step 1: 写失败测试**

在 `crates/duan-cli/tests/generated_runner.rs` 增加：

```rust
#[test]
fn build_plan_uses_resolved_versions() {
    let manifest = tiny_manifest();
    let resolved = BTreeMap::from([("tiny-motion".to_owned(), "0.1.3".to_owned())]);
    let plan = BuildPlan::from_manifest(
        &manifest,
        "scenarios/tiny.duan",
        Some(BuildRegistry::new(
            "duan-private",
            "sparse+https://registry.example.test/index/",
        )),
        &resolved,
    );

    assert_eq!(
        plan.package_dependencies(),
        &[PackageDependency::new("tiny-motion", "0.1.3")]
    );
}
```

在 `crates/duan-cli/tests/cli_smoke.rs` 增加：

```rust
#[test]
fn runner_generate_uses_locked_version() {
    let tempdir = tempfile::tempdir().expect("create tempdir");
    let out_dir = tempdir.path().join("runner");
    let scenario = tempdir.path().join("scenario.duan");
    fs::write(
        &scenario,
        r#"
scenario:
  id: tiny_demo
  package: tiny-motion

packages:
  - id: tiny-motion
    version: "^0.1"
    registry: duan-private
"#,
    )
    .expect("write scenario");
    fs::write(
        tempdir.path().join("duan.lock"),
        r#"{
  "version": 2,
  "registries": {
    "duan-private": "sparse+https://registry.example.test/index/"
  },
  "packages": [
    {
      "id": "tiny-motion",
      "requirement": "^0.1",
      "version": "0.1.3",
      "source": "registry:duan-private",
      "checksum": "sha256:test"
    }
  ]
}"#,
    )
    .expect("write lock");

    let output = duan()
        .args([
            "generate",
            &scenario.to_string_lossy(),
            "--runner-dir",
            &out_dir.to_string_lossy(),
        ])
        .output()
        .expect("run duan generate");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let cargo_toml = fs::read_to_string(out_dir.join("Cargo.toml")).expect("read Cargo.toml");
    assert!(cargo_toml.contains("version = \"0.1.3\""));
    assert!(!cargo_toml.contains("^0.1"));
}

#[test]
fn runner_generate_rejects_multiple_registries() {
    let tempdir = tempfile::tempdir().expect("create tempdir");
    let out_dir = tempdir.path().join("runner");
    let scenario = tempdir.path().join("scenario.duan");
    fs::write(
        &scenario,
        r#"
scenario:
  id: tiny_demo
  package: tiny-motion

packages:
  - id: tiny-motion
    version: "^0.1"
    registry: duan-private
"#,
    )
    .expect("write scenario");
    fs::write(
        tempdir.path().join("duan.lock"),
        r#"{
  "version": 2,
  "registries": {
    "duan-private": "sparse+https://registry.example.test/index/",
    "duan-other": "sparse+https://other.example.test/index/"
  },
  "packages": [
    {
      "id": "tiny-motion",
      "requirement": "^0.1",
      "version": "0.1.3",
      "source": "registry:duan-private",
      "checksum": "sha256:test"
    }
  ]
}"#,
    )
    .expect("write lock");

    let output = duan()
        .args([
            "generate",
            &scenario.to_string_lossy(),
            "--runner-dir",
            &out_dir.to_string_lossy(),
        ])
        .output()
        .expect("run duan generate");

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("one registry"));
}
```

- [ ] **Step 2: 运行测试，确认失败**

Run: `cargo test -p duan-cli --test generated_runner --test cli_smoke`
Expected: 编译失败，提示 `from_manifest` 参数数量不对

- [ ] **Step 3: 修改 BuildPlan 签名**

`crates/duan-cli/src/build/mod.rs` 中 `from_manifest` 增加参数，并把注册表改为可选：

```rust
    pub fn from_manifest(
        manifest: &Manifest,
        scenario_path: impl Into<PathBuf>,
        registry: Option<BuildRegistry>,
        resolved_versions: &BTreeMap<String, String>,
    ) -> Self {
        let package_dependencies = manifest
            .packages
            .iter()
            .map(|package| {
                PackageDependency::with_version(
                    crate_name_from_package_id(&package.id),
                    resolved_versions.get(&package.id).cloned(),
                )
            })
            .collect();

        Self {
            runner_crate_name: runner_name_from_scenario(&manifest.scenario.id),
            version: env!("CARGO_PKG_VERSION").to_string(),
            registry,
            scenario_path: scenario_path.into(),
            package_dependencies,
            dependency_paths: BTreeMap::new(),
        }
    }

    pub fn registry(&self) -> Option<&BuildRegistry> {
        self.registry.as_ref()
    }
```

`BuildPlan` 的 `registry` 字段改为 `Option<BuildRegistry>`。`duan_dependency` 改为返回 `BuildResult<CrateDependency>`：

```rust
    fn duan_dependency(&self) -> BuildResult<CrateDependency> {
        if let Some(dependency) = self.path_dependency("duan") {
            return Ok(dependency
                .with_features(&["execution"])
                .without_default_features());
        }
        let registry = self.registry.as_ref().ok_or_else(|| {
            BuildError::InvalidRunnerProject(
                "runner needs a registry for the duan dependency".to_owned(),
            )
        })?;
        Ok(
            CrateDependency::registry("duan", &self.version, registry.name())
                .with_features(&["execution"])
                .without_default_features(),
        )
    }
```

`to_runner_project` 第一行改为 `let mut dependencies = vec![self.duan_dependency()?];`，注册表字段改为：

```rust
            registry: self.registry.as_ref().map(|registry| RegistryConfig {
                name: registry.name.clone(),
                index: registry.index.clone(),
            }),
```

`package_dependency` 里取注册表时改为：

```rust
        let registry = self.registry.as_ref().ok_or_else(|| {
            BuildError::InvalidRunnerProject(format!(
                "dependency `{}` needs a registry",
                package.crate_name
            ))
        })?;

        Ok(CrateDependency::registry(
            package.crate_name.clone(),
            version,
            registry.name(),
        ))
```

`crates/duan-cli/src/build/runner_project.rs` 同步修改：

```rust
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct RunnerProject {
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) registry: Option<RegistryConfig>,
    pub(crate) scenario_path: String,
    pub(crate) dependencies: Vec<CrateDependency>,
    pub(crate) installs: Vec<PackageInstall>,
}
```

`write_runner_project` 只在有注册表时写配置文件：

```rust
    if let Some(registry) = &project.registry {
        write_file(
            output_dir.join(".cargo").join("config.toml"),
            render_cargo_config(registry).into_bytes(),
        )?;
    }
```

`render_cargo_config` 改为接收单个注册表：

```rust
fn render_cargo_config(registry: &RegistryConfig) -> String {
    format!(
        "[registries.{}]\nindex = {:?}\n",
        registry.name, registry.index
    )
}
```

`validate_project` 只在有注册表时校验：

```rust
    if let Some(registry) = &project.registry {
        validate_not_empty("registry name", &registry.name)?;
        validate_not_empty("registry index", &registry.index)?;
    }
```

- [ ] **Step 4: 修改 generate**

`crates/duan-cli/src/commands.rs` 的 `run_generate` 改为：

```rust
fn run_generate(args: GenerateArgs) -> Result<()> {
    let manifest = load_scenario(&args.scenario)?;
    let lock = validate_scenario_lock(&args.scenario, &manifest)?;
    let resolved = lock
        .as_ref()
        .map(|lock| lock.resolved_versions())
        .unwrap_or_default();
    for package in &manifest.packages {
        if package.path.is_none() && !resolved.contains_key(&package.id) {
            return Err(CliError::MissingLockedVersion {
                package: package.id.clone(),
            });
        }
    }
    let output_dir = resolve_runner_dir(&args.scenario, args.runner_dir);
    let registry = build_registry(lock.as_ref())?;
    let plan = BuildPlan::from_manifest(
        &manifest,
        &args.scenario,
        registry,
        &resolved,
    );
    let plan = plan.with_dependency_paths(local_dependency_paths(&args.scenario, &manifest)?);
    GeneratedRunner::write(&plan, &output_dir).map_err(|source| CliError::GenerateRunner {
        scenario: args.scenario.clone(),
        output_dir: output_dir.clone(),
        source: Box::new(source),
    })?;
    println!("generated: {}", output_dir.display());
    Ok(())
}

fn build_registry(lock: Option<&ScenarioLock>) -> Result<Option<BuildRegistry>> {
    let Some(lock) = lock else {
        return Ok(None);
    };
    match lock.registries.len() {
        0 => Ok(None),
        1 => {
            let (name, index) = lock.registries.iter().next().expect("one registry");
            Ok(Some(BuildRegistry::new(name.clone(), index.clone())))
        }
        _ => Err(CliError::MultipleRegistries),
    }
}
```

`crates/duan-cli/src/error.rs` 增加：

```rust
    #[error("package `{package}` has no locked version; run `duan install` first")]
    MissingLockedVersion { package: String },

    #[error("runner generation supports one registry; the scenario lock lists more than one")]
    MultipleRegistries,
```

同时删除 `GenerateArgs` 的 `registry_name` 和 `registry_index` 字段：

```rust
#[derive(Debug, Args)]
struct GenerateArgs {
    scenario: PathBuf,

    #[arg(long)]
    runner_dir: Option<PathBuf>,
}
```

- [ ] **Step 5: 更新测试里的调用**

`crates/duan-cli/tests/generated_runner.rs` 中其余 6 处 `BuildPlan::from_manifest` 调用都使用 `tiny_manifest()`。在原有 `BuildRegistry::new(...)` 外面包一层 `Some(...)`，并在后面补上：

```rust
        &BTreeMap::from([("tiny-motion".to_owned(), "0.1.0".to_owned())]),
```

`runner_generate_writes_project_without_building_it` 删除 `--registry-name` 和 `--registry-index` 两个参数，因为该场景只含 path 包。

`build_plan_from_manifest_captures_generated_runner_inputs` 里的注册表断言同步改为：

```rust
    assert_eq!(
        plan.registry(),
        Some(&BuildRegistry::new(
            "duan-private",
            "sparse+https://registry.example.test/api/v1/crates/"
        ))
    );
```

- [ ] **Step 6: 运行测试**

Run: `cargo test -p duan-cli --test generated_runner --test cli_smoke`
Expected: 全部通过

- [ ] **Step 7: 跑门禁并提交**

Run:

```powershell
cargo fmt --all
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-targets --all-features
```

提交：

```powershell
git add -- crates/duan-cli/src/build/mod.rs crates/duan-cli/src/build/runner_project.rs crates/duan-cli/src/commands.rs crates/duan-cli/src/error.rs crates/duan-cli/tests/generated_runner.rs crates/duan-cli/tests/cli_smoke.rs
git commit -m "生成器使用锁定的包版本" -m @'
- 运行器依赖改为读取场景锁里的精确版本
- 缺少锁定版本时提示先执行安装
'@
```

---

### Task 3: 同步安装文档

**Files:**
- Modify: `docs/platform-design.md`
- Modify: `docs/scenario-project.md`
- Modify: `docs/registry.md`
- Modify: `docs/architecture.md`
- Modify: `docs/package-authoring.md`
- Modify: `README.md`

**Interfaces:**
- Consumes: Task 1 和 Task 2 的命令行为

- [ ] **Step 1: 更新平台设计**

`docs/platform-design.md` 的 `## Package Installation` 一节改为当前状态：

- `duan install` 按清单要求解析注册表包，写 `duan.lock`
- 锁顶层 `version` 为 2，记录 `requirement`、`version`、`source` 和 `checksum`
- `duan generate` 只读锁，不访问网络
- 安装缓存 `.duan/packages/` 和 `duan.json` 属于第二期

同时删除 `## Current Implementation Status` 里“scenario-project lock files ... remain”这类已经过期的表述。

- [ ] **Step 2: 更新场景项目文档**

`docs/scenario-project.md` 的锁段落写明：

```text
duan.lock 是 JSON，顶层 version 是文件格式版本
packages[].requirement 来自清单
packages[].version 是解析后的精确版本
path 包只记录 source 和 features
```

并说明第一次使用前执行 `duan install`。

- [ ] **Step 3: 更新仓库文档**

`docs/registry.md` 增加安装流程：

```text
duan install <scenario>
duan generate <scenario>
duan build <scenario>
```

写明认证完全交给 Cargo，DUAN 不保存 token，`--registry NAME=INDEX` 只在需要临时覆盖时使用。

- [ ] **Step 4: 更新其余文档**

- `docs/architecture.md` 把“registry install cache and editor install flow remain open”改为“install 和锁已实现，安装缓存与编辑器接入待第二期”
- `docs/package-authoring.md` 的 Scenario flows 条目改成“安装、锁、生成和执行可用”
- `README.md` 的命令列表加入 `duan install <scenario>`

- [ ] **Step 5: 检查文档格式**

Run: `git diff --check`
Expected: 无输出

- [ ] **Step 6: 跑完整门禁并提交**

Run:

```powershell
./scripts/verify.ps1
./scripts/verify-examples.ps1
```

提交：

```powershell
git add -- docs/platform-design.md docs/scenario-project.md docs/registry.md docs/architecture.md docs/package-authoring.md README.md
git commit -m "同步注册表安装文档" -m @'
- 记录安装命令，锁 v2 和精确版本的职责
- 标明安装缓存和编辑器接入仍属第二期
'@
```

---

## Verification Matrix

| 层级 | 命令 | 通过标准 |
| --- | --- | --- |
| 锁模型 | `cargo test -p duan --test scenario_lock` | 往返、过期版本、特性、包集合全部覆盖 |
| 安装编排 | `cargo test -p duan-cli --lib install` | 假解析器覆盖成功、锁定和 checksum 变化 |
| 安装命令 | `cargo test -p duan-cli --test install` | path 包写锁、非法参数、过期包集合 |
| 生成器 | `cargo test -p duan-cli --test generated_runner` | 使用锁定版本，无绝对路径 |
| CLI 回归 | `cargo test -p duan-cli --test cli_smoke` | 锁 v2 夹具全部通过 |
| 全量 | `./scripts/verify.ps1` | 格式、检查、clippy、测试、文档通过 |
| 示例 | `./scripts/verify-examples.ps1` | 两个场景生成、构建、执行成功 |

## 未覆盖边界

- Cargo 实际联网解析只在手动集成时验证，不进入默认门禁
- 多注册表同名包优先级不在本计划内
- `.duan/packages/` 安装缓存和 `duan.json` 属于第二期
- 编辑器仓库不在本计划内

## Self-Review

- 规格覆盖：锁 v2、安装命令、Cargo 解析、精确版本生成、文档同步都有对应任务
- 占位符检查：没有 TBD、TODO 或空泛步骤
- 类型一致性：`ResolvedVersion`、`InstallRequest`、`InstalledPackage`、`PackageResolver` 在任务之间使用同一组名称
