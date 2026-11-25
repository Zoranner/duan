# DUAN 公开库与命令行迁移实施计划

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** 把当前 8 个框架 crate 收敛为 `duan`、`duan-macros`、`duan-cli` 三个 package，并落地动作优先 CLI、feature 分层和单库使用方式。

**Architecture:** 把 runtime、scenario、catalog、execution 的源码合并到 `crates/duan/src/` 的模块中；把 `duan-build` 的 runner 生成和 Cargo 编排合并到 `duan-cli`。`duan-macros` 保持独立 proc-macro package，只包含宏实现。

**Tech Stack:** Rust 2021、Cargo workspace、clap、serde、serde_yaml、inventory、thiserror、syn/quote、PowerShell。

**Spec:** `docs/superpowers/specs/2026-11-25-duan-library-surface-design.md`

## Global Constraints

- 目标 package 只有 `duan`、`duan-macros`、`duan-cli`；示例 package 仍是 workspace member，但 `publish = false`。
- `runtime` 始终编译；`scenario`、`packages`、`execution`、`macros` 通过 feature 控制。
- `duan-macros` 只实现宏；不得包含 runtime、scenario、catalog、execution 的公共类型。
- CLI 采用动作优先：`validate`、`generate`、`build`、`run`、`inspect`、`deliver`。
- 不保留旧 crate 名、旧 CLI 命令或兼容别名。
- 不自动生成 runner；`build` 和 `run` 要求 runner 已存在。
- runner 目录固定为 `<scenario-dir>/.duan/build/runner`，目录名保持 `runner`。
- 不 push、不 tag、不发布、不创建远端状态。

---

### Task 1: 建立 `duan` runtime 模块

**Files:**
- Move: `crates/duan-runtime/src/**` -> `crates/duan/src/runtime/**`
- Move: runtime tests/benches/docs/README -> `crates/duan/`
- Modify: `crates/duan/src/lib.rs`
- Modify: `crates/duan/Cargo.toml`

**Interfaces:**
- Produces: `duan::runtime` 模块和 `duan::{World, Entity, Domain, ...}` 根级重导出。
- Produces: runtime 内部 `crate::component`、`crate::domain` 等私有别名继续可用。
- Produces: 原 runtime 内部 `runtime` 子模块改名为 `engine`。

- [x] **Step 1: Move runtime source and rename internal module**

把 `crates/duan-runtime/src` 移到 `crates/duan/src/runtime`。把其中的 `runtime/` 子目录改名为 `engine/`。在 `crates/duan/src/runtime/mod.rs` 中声明 `pub(crate) mod engine;`，并把 `pub use runtime::timers` 改为 `pub use engine::timers`。

- [x] **Step 2: Rewrite runtime internal paths**

把 runtime 源码里的 `crate::runtime` 引用机械替换为 `crate::engine`。不要改新顶层 `crate::runtime` 的声明。

- [x] **Step 3: Add root aliases and public exports**

在 `crates/duan/src/lib.rs` 中加入：

```rust
pub mod runtime;

pub(crate) use runtime::{
    component, derive, diagnostics, domain, entity, event, prelude, snapshot, storage, type_set,
    world,
};

pub use runtime::{
    belief, component_set, domain_set, intent, reality, Belief, Component, ComponentBundle,
    ComponentKind, ComponentSet, Domain, DomainContext, DomainSet, Entity, EntityContext,
    EntityId, EntityWritable, Event, Intent, Lifecycle, LogLevel, LogSink, LoggerHandle, Observer,
    Reaction, Reality, Snapshot, Storage, TimeClock, Timer, TimerCallback, World, WorldBuildError,
    WorldBuilder, NAME, VERSION,
};
```

保留 `duan::runtime::diagnostics`、`duan::runtime::storage` 等高级模块路径。

- [x] **Step 4: Move tests, benches and docs**

测试改为 `crates/duan/tests/runtime_*.rs`，bench 移到 `crates/duan/benches/`，文档移到 `crates/duan/docs/runtime/`，README 移到 `crates/duan/README.md`。测试和 bench 中的 `duan_runtime::` 改为 `duan::`。

- [x] **Step 5: Merge runtime manifest settings**

在 `crates/duan/Cargo.toml` 加入 `ordered-float`、`criterion`、`serde_json` 和原来的 7 个 `[[bench]]` 目标。

- [x] **Step 6: Verify runtime-only build**

Run:

```powershell
cargo check -p duan --no-default-features
```

Expected: PASS，且不依赖 scenario、packages、execution、macros。

### Task 2: 合并 scenario 模块

**Files:**
- Move: `crates/duan-scenario/src/**` -> `crates/duan/src/scenario/**`
- Move: scenario tests -> `crates/duan/tests/scenario_manifest.rs`
- Modify: `crates/duan/src/lib.rs`
- Modify: `crates/duan/Cargo.toml`

**Interfaces:**
- Produces: `duan::scenario::{Manifest, Value, load_from_path, load_yaml_str, validate_manifest}`。
- Feature `scenario` 启用 serde、serde_yaml、thiserror。

- [x] **Step 1: Move source and gate module**

把 scenario 的 `lib.rs` 改成 `scenario/mod.rs`，其余模块一起移动。在 `duan/src/lib.rs` 增加 `#[cfg(feature = "scenario")] pub mod scenario;`。

- [x] **Step 2: Add optional dependencies and feature**

在 `duan/Cargo.toml` 增加可选依赖：

```toml
serde = { version = "1", features = ["derive"], optional = true }
serde_yaml = { version = "0.9", optional = true }
thiserror = { version = "1", optional = true }
```

Feature:

```toml
scenario = ["dep:serde", "dep:serde_yaml", "dep:thiserror"]
```

- [x] **Step 3: Verify scenario feature**

Run:

```powershell
cargo check -p duan --no-default-features --features scenario
```

Expected: PASS。

### Task 3: 合并 packages 模块

**Files:**
- Move: `crates/duan-catalog/src/**` -> `crates/duan/src/packages/**`
- Move: catalog tests -> `crates/duan/tests/packages_*.rs`
- Modify: `crates/duan/src/lib.rs`
- Modify: `crates/duan/Cargo.toml`
- Modify: `crates/duan-macros/src/lib.rs`

**Interfaces:**
- Produces: `duan::packages::{Package, PackageId, ItemId, Registry, FactoryRegistry, Schema, AssemblyPlan, ...}`。
- Feature `packages` 依赖 `scenario`，并启用 inventory、serde_json、toml、serde。
- 宏生成路径从 `::duan::catalog::` 改为 `::duan::packages::`。

- [x] **Step 1: Move catalog source and tests**

把 `duan-catalog/src/lib.rs` 改成 `packages/mod.rs`，其余模块一起移动。测试改名为 `packages_assembly.rs`、`packages_metadata.rs`、`packages_registry.rs`。

- [x] **Step 2: Rewrite internal imports**

在 `crates/duan/src/packages/**` 中：

```text
duan_runtime:: -> crate::runtime::
duan_scenario:: -> crate::scenario::
```

保留 `pub use crate::scenario::Value;`，runtime 类型只重导出 package 层实际需要的项。

- [x] **Step 3: Gate packages module**

在 `duan/src/lib.rs` 增加 `#[cfg(feature = "packages")] pub mod packages;`。在 `duan/Cargo.toml` 增加 `inventory`、`serde_json`、`toml` 可选依赖，并设置：

```toml
packages = ["scenario", "dep:inventory", "dep:serde", "dep:serde_json", "dep:toml"]
```

- [x] **Step 4: Update macro paths**

把 `crates/duan-macros/src/lib.rs` 中所有 `::duan::catalog::` 替换为 `::duan::packages::`，同步更新宏 UI 测试。

- [x] **Step 5: Verify packages feature**

Run:

```powershell
cargo check -p duan --no-default-features --features packages
```

Expected: PASS。

### Task 4: 合并 execution 模块

**Files:**
- Move: `crates/duan-exec/src/**` -> `crates/duan/src/execution/**`
- Move: exec tests -> `crates/duan/tests/execution_smoke.rs`
- Modify: `crates/duan/src/lib.rs`
- Modify: `crates/duan/Cargo.toml`

**Interfaces:**
- Produces: `duan::execution::{Executor, ExecutionReport, ExecutionStatus, ExecError, ExecResult}`。
- Rename: `RunReport` -> `ExecutionReport`；`RunStatus` -> `ExecutionStatus`；`Executor::run` -> `Executor::execute`。
- Feature `execution` 依赖 `packages` 和 `scenario`。

- [x] **Step 1: Move source and rewrite imports**

把 `duan-exec/src/lib.rs` 改成 `execution/mod.rs`，`error.rs` 一起移动。把 `duan_catalog::`、`duan_runtime::`、`duan_scenario::` 分别改为 `crate::packages::`、`crate::runtime::`、`crate::scenario::`。

- [x] **Step 2: Rename execution API**

把执行报告和状态改为 `ExecutionReport`、`ExecutionStatus`，把执行方法改为 `Executor::execute`。保留 `preflight` 和 `RunOptions`。

- [x] **Step 3: Gate module and verify**

在 `duan/src/lib.rs` 增加 `#[cfg(feature = "execution")] pub mod execution;`，并设置：

```toml
execution = ["packages", "scenario"]
```

Run:

```powershell
cargo check -p duan --no-default-features --features execution
```

Expected: PASS。

### Task 5: 收紧宏测试边界

**Files:**
- Move: `crates/duan-macros/tests/**` -> `crates/duan/tests/macros_*.rs` 和 `crates/duan/tests/ui/**`
- Delete: `crates/duan-macros/tests/support/duan-shim/**`
- Modify: `crates/duan-macros/Cargo.toml`
- Modify: `crates/duan/Cargo.toml`

**Interfaces:**
- `duan-macros` 只保留宏实现，不再有测试 shim。
- 宏测试通过真实 `duan` facade 运行。

- [x] **Step 1: Move macro tests**

把宏测试和 UI 测试移到 `crates/duan/tests/`，把 `duan::catalog` 改成 `duan::packages`。

- [x] **Step 2: Remove shim**

删除 `duan-macros/tests/support/duan-shim`，从 `duan-macros` 移除 shim 和 `trybuild` dev-dependencies；在 `duan` 增加 `trybuild` dev-dependency。

- [x] **Step 3: Verify macro tests**

Run:

```powershell
cargo test -p duan --test macros_metadata --all-features
```

Expected: PASS。

### Task 6: 合并 build 到 CLI，改为动作优先

**Files:**
- Move: `crates/duan-build/src/**` -> `crates/duan-cli/src/build/**`
- Move: `crates/duan-build/tests/generated_runner.rs` -> `crates/duan-cli/tests/generated_runner.rs`
- Create: `crates/duan-cli/src/lib.rs`
- Modify: `crates/duan-cli/src/main.rs`
- Modify: `crates/duan-cli/src/commands.rs`
- Modify: `crates/duan-cli/src/error.rs`
- Modify: `crates/duan-cli/Cargo.toml`
- Modify: `crates/duan-cli/tests/cli_smoke.rs`

**Interfaces:**
- CLI commands: `validate`、`generate`、`build`、`run`、`inspect`、`deliver`。
- `generate`、`build`、`run` 使用 `--runner-dir`，默认 `<scenario-dir>/.duan/build/runner`。
- 生成 runner 只依赖 `duan` 和业务 package。

- [x] **Step 1: Move build code and expose CLI lib**

把 `duan-build/src/lib.rs` 移到 `duan-cli/src/build/mod.rs`，`runner_project.rs` 一起移动。新建 `duan-cli/src/lib.rs` 暴露 `build`、`commands` 和 `error`，`main.rs` 调用库入口。

- [x] **Step 2: Rewrite command enum**

把嵌套的 `Scenario`/`Runner`/`Package` 命令改成顶层的 `Validate`、`Generate`、`Build`、`Run`、`Inspect`、`Deliver`。`Build` 和 `Run` 接受 scenario 和可选 `--runner-dir`，默认路径由 scenario 推导。

- [x] **Step 3: Update generated runner template**

生成模板只添加 `duan` 和业务 package，`duan` 依赖使用：

```toml
duan = { version = "0.1", default-features = false, features = ["execution"] }
```

`main.rs` 使用 `duan::scenario::load_from_path`、`duan::packages::Registry`、`duan::execution::Executor::execute`。

- [x] **Step 4: Update CLI tests**

把 `cli_smoke.rs` 和 `generated_runner.rs` 改为新命令与新依赖断言，确认生成的 Cargo.toml 不含 `duan-exec` 或 `duan-scenario`。

- [x] **Step 5: Verify CLI**

Run:

```powershell
cargo test -p duan-cli --all-targets --all-features
```

Expected: PASS。

### Task 7: 更新示例、脚本和当前文档

**Files:**
- Modify: `examples/packages/**/Cargo.toml`
- Modify: `examples/runtime/**/Cargo.toml`
- Modify: `examples/**/*.rs`
- Modify: `scripts/verify-examples.ps1`
- Modify: `README.md`
- Modify: `docs/**` 当前文档
- Modify: `crates/duan/README.md`

**Interfaces:**
- 示例只使用 `duan` 入口。
- 脚本使用动作优先命令。

- [x] **Step 1: Update examples**

示例 package 使用 `duan = { workspace = true, features = ["macros", "packages"] }`；runtime 示例使用指向 `crates/duan` 的 runtime-only 依赖。把 `duan_runtime::` 改成 `duan::`，把 `duan::catalog` 改成 `duan::packages`。

- [x] **Step 2: Update verification script**

把 `scripts/verify-examples.ps1` 改为：

```powershell
Invoke-Duan @("validate", $scenario) | Out-Null
Invoke-Duan @("generate", $scenario, "--runner-dir", $runnerDir) | Out-Null
Invoke-Duan @("build", $scenario, "--runner-dir", $runnerDir) | Out-Null
$runOutput = Invoke-Duan @("run", $scenario, "--runner-dir", $runnerDir)
```

- [x] **Step 3: Update current docs**

更新 README、architecture、platform design、package naming 和 runtime README 中的 8 crate 拓扑、旧 crate 名、`duan::catalog` 和旧 CLI 命令。历史 review、archive 和 superpowers 过程文档保留历史口径。

- [x] **Step 4: Verify examples**

Run:

```powershell
./scripts/verify-examples.ps1
```

Expected: 两个场景均报告 `status: Executed`。

### Task 8: 删除旧 crate 并全量验证

**Files:**
- Delete: `crates/duan-runtime/`
- Delete: `crates/duan-scenario/`
- Delete: `crates/duan-catalog/`
- Delete: `crates/duan-exec/`
- Delete: `crates/duan-build/`
- Modify: `Cargo.toml`
- Modify: `scripts/verify.ps1`

**Interfaces:**
- Workspace members: 三个框架 package + examples。
- Feature matrix: runtime-only、scenario、macros+packages、execution、default。

- [x] **Step 1: Delete old crates and clean workspace**

删除五个旧 crate 目录，清理根 `Cargo.toml` 中不再存在的 workspace dependency 和 `exclude`。

- [x] **Step 2: Add feature matrix checks**

在 `scripts/verify.ps1` 中增加：

```powershell
Invoke-Cargo @("check", "-p", "duan", "--no-default-features")
Invoke-Cargo @("check", "-p", "duan", "--no-default-features", "--features", "scenario")
Invoke-Cargo @("check", "-p", "duan", "--no-default-features", "--features", "macros,packages")
Invoke-Cargo @("check", "-p", "duan", "--no-default-features", "--features", "execution")
```

- [x] **Step 3: Run full gate**

```powershell
./scripts/verify.ps1
./scripts/verify-examples.ps1
```

Expected: PASS。

- [x] **Step 4: Verify package surface**

```powershell
cargo metadata --no-deps --format-version 1
cargo package -p duan-macros --allow-dirty
```

Expected: 框架 package 只有 `duan`、`duan-macros`、`duan-cli`；示例 package 保持 `publish = false`。

## Final Acceptance

- [x] `crates/` 下只有 3 个框架 package。
- [x] `duan` 默认 feature 和四个微操配置都能编译。
- [x] CLI 只接受动作优先命令。
- [x] 两个 scenario 完成 validate → generate → build → run。
- [x] 生成 runner 只依赖 `duan` 和业务包。
- [x] 当前文档不再把旧 crate 或旧命令写成现状。
- [x] 未执行 push、tag、发布或远端修改。
