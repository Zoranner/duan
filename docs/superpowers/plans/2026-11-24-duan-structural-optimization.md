# DUAN 结构性优化实施计划

> **状态：已被取代。** 仓库拓扑、根 workspace、子模块处理和 `duan-exec` 命名以 `docs/superpowers/specs/2026-11-25-duan-repository-redesign.md` 与 `docs/repository-migration.md` 为准。本文件保留为历史计划和问题背景，不再作为执行依据。

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 把 DUAN 从可运行原型收口为可复现、可扩展、可交付的工程基线：唯一用户入口、统一投影契约、闭环输出与构建、单一编辑器契约、可发布包。

**Architecture:** 保持现有 crate 拆分和“父仓非 workspace”的拓扑。`duan` 是唯一用户入口；`duan-runtime` 只保留热运行时；`duan-catalog` 提供 metadata、schema 和统一投影契约；`duan-exec`（原 `duan-runner`）负责执行与输出端口；`duan-build` 负责生成 runner、路径、锁和 cache；`duan-cli` 只做命令编排；`duan-editor` 从 Rust DTO 生成 TypeScript 类型。

**Tech Stack:** Rust 2021、Cargo、clap、serde/serde_json、inventory、thiserror、syn/quote、TypeScript/Vite/Bun、PowerShell。

**Spec:** `docs/reviews/2026-11-24-工程体系评审.md`（问题依据）、`docs/platform-design.md`（长期设计权威）、`docs/package-naming.md`、`docs/scenario-project.md`、`docs/package-authoring.md`。

## Execution Status

First execution batch completed on 2026-11-24:

- Phase 0 is complete: clippy regression fixed, toolchain and `rust-version` added, package matrix added, formatting files added, Windows CI workflow added.
- Phase 1 is complete except the `duan-runner` -> `duan-exec` rename: the rename was not applied because it requires explicit authorization to rename the remote repository. `duan-runner` keeps its name, and `docs/package-naming.md` records the deferred target.
- Runtime library target is now `duan_runtime`; runtime examples, benches, tests, and current runtime docs use `duan_runtime`.
- `duan-runner` now exposes `preflight()` and `run()` with accurate semantics; generated runner templates use `run()`.
- Authoring macros reject invalid item id segments at compile time; `Package::collect` takes a validated `PackageId`.
- Duplicate item ids remain a registry-level `DuplicateItem` check; macros cannot see other macro invocations, so there is no compile-fail duplicate-id test.
- Verification: `scripts/verify-rust.ps1` passes; both example runners regenerate, build, and execute.
- Phase 2-5 are not started. The next batch is the introspection/projection contract.

Deviations from the text below:

- The package matrix is `scripts/packages.json`, not `scripts/packages.toml`, because the repository's verification script runs on Windows PowerShell 5.1, which has no built-in TOML parser.
- The CI workflow currently has the Windows Rust job only; the Linux path job is deferred to the path-portability phase.

## Global Constraints

- 0.1.x 阶段允许破坏性调整；不保留旧 lib 名、旧 API 别名、旧 fixture 模型或兼容双轨。
- 保持父仓不是 Cargo workspace 的拓扑。用 `scripts/packages.json`、固定 toolchain、CI 和结构检查补足治理，不引入根 workspace 作为补丁。
- 输出先放在 `duan-exec` 内部模块；不新建 `duan-output` crate。只有出现第二种独立输出后端时才抽取。
- 生成的 runner 项目不得包含绝对路径、Windows 盘符或反斜杠默认路径；开发用本地 path，交付用 registry 依赖。
- 编辑器不维护手写重复模型；TypeScript 类型由 Rust DTO 生成，并加漂移门禁。
- 每个任务必须独立验证；跨仓重命名和功能改造分开提交；父仓 gitlink 更新单独提交。
- 未经明确授权，不 push、不 tag、不发布、不改远端仓库。`duan-exec` 的远端仓库重命名是单独决策点。
- 完成标准是“命令通过 + 产物正确 + 干净检出可复现”，不是只编译通过。

## Baseline And Problem Statement

当前仓库事实：

- 父仓管理 9 个 package 子模块和 6 个 example package；没有根 workspace，也没有 CI。
- `scripts/verify-rust.ps1` 手写 15 个 Cargo 包，当前在 `duan-build` 的 clippy 阶段失败：`packages/duan-build/tests/generated_runner.rs:242` 触发 `clippy::unneeded_wildcard_pattern`，exit 101。
- `duan-runner` 的 `run()` 只做 planned-only 预检，真正执行走 `run_with_factories()`；名字和行为不一致。
- `duan-runtime` 的 `[lib] name = "duan"`，和用户 facade `duan` 重名，靠 Cargo dependency alias 区分。
- `duan-scenario` 解析并校验 `outputs`，但 `duan-runner` 只执行 `world.step`，没有任何输出写入。
- catalog 只有 schema 元数据；runtime 只有泛型 `get/iter`；没有把组件/事件投影成值对象的链路。
- 编辑器使用一套手写 TS 模型（`systems`、`archetype`、`durationSeconds` 等），与 Rust catalog/scenario 结构不同；没有 `tsconfig.json`、typecheck、lint、test 和 `bun.lock`。
- 生成的 runner `Cargo.toml` 含 `E:/...` 绝对路径；构建不使用 `--locked`；`.duan` 内的 `Cargo.lock` 被整体忽略。
- proc macro 不校验 item id，生成代码用 `expect("valid item id")`；`Package::collect(&str)` 也直接 `expect`。
- `serde_yaml 0.9` 已标记 deprecated；9 个 package 中只有 `duan-runtime` 有 `LICENSE`；`duan-scenario` 缺 `repository` 元数据。
- 当前工作区 `.gitmodules` 有未提交的 URL 改动；本地 9 个包目录是独立 clone，不是标准 submodule 布局。

这些问题不是九个独立 bug。输出、编辑器、构建和发布都依赖同一条“运行时内省 → catalog 投影 → 消费者”链路；先补链路，再改消费者。

## Target Structure

```text
duan（唯一用户入口，facade）
 ├─ duan-runtime（hot runtime，lib 名 duan_runtime）
 ├─ duan-macros（authoring macros + projection registrations）
 └─ duan-catalog（metadata/schema/projection registry）

duan-exec（原 duan-runner；执行 + 输出端口）
duan-build（runner project/path/lock/cache）
duan-cli（命令编排）
duan-editor（由 Rust DTO 生成 TS 类型）
```

依赖方向：

```text
duan-catalog  -> duan-runtime / duan-scenario
duan-exec     -> duan-catalog / duan-runtime / duan-scenario
duan-build    -> duan-catalog / duan-scenario
duan-cli      -> duan-build / duan-catalog / duan-scenario
duan          -> duan-runtime / duan-macros / duan-catalog
```

不允许出现反向依赖。runtime 不依赖 catalog、exec、build、cli、editor；catalog 不依赖 exec、build、cli；cli 不承载业务规则。

## Decisions

| 决策 | 结论 | 理由 |
| --- | --- | --- |
| runtime lib 名 | 改为 `duan_runtime` | `duan` 只保留给 facade，消除双入口歧义 |
| `duan-runner` 包名 | 改为 `duan-exec`，单独一批完成 | 目标命名已确定；在执行库真正成形前改名，避免以后带着输出代码再迁移 |
| `duan-exec` 远端仓库重命名 | 需要明确授权；未授权则保留 `duan-runner` 并同步修改 target 文档 | 不制造“包名改了、仓库名没改”的半迁移状态 |
| 输出归属 | `duan-exec` 内部 `output` 模块 | 输出是执行适配层；当前没有第二种后端，先不增加 crate |
| 根 workspace | 不引入 | package 是独立仓库、独立发布；用矩阵、toolchain、CI 补治理 |
| 编辑器类型 | `ts-rs` 从 Rust DTO 生成 | 单一契约源；避免手写平行模型 |
| MSRV | 开发/CI 先固定 1.98.0；`rust-version` 由实测决定 | 当前工具链是 1.98；不凭感觉写更低版本 |
| `serde_yaml` | 迁移到维护中的 `serde_yaml_ng`；若语法不兼容则冻结并记录 | 场景入口不能长期依赖 deprecated parser |
| 兼容策略 | 0.1.x 直接破坏，不做双轨 | 早期阶段，兼容层会掩盖结构问题 |

## Contract Design

### Runtime entity introspection

输出和编辑器都需要知道“世界里有哪些实体、它们是什么类型”。在 `duan-runtime` 增加：

```rust
pub trait Entity {
    fn bundle() -> impl ComponentBundle + Send + 'static;
    fn tick(&mut self, _ctx: &mut EntityContext<'_>) {}
    fn type_id() -> &'static str {
        std::any::type_name::<Self>()
    }
}

impl World {
    pub fn entity_ids(&self) -> impl Iterator<Item = EntityId> + '_;
    pub fn entity_type(&self, id: EntityId) -> Option<&'static str>;
}
```

`World::spawn` / `spawn_with` 写入实体类型表，`despawn` 删除。`#[entity(id = "...")]` 用 `ITEM_ID` 覆盖 `Entity::type_id`。这样 reaction 动态生成的实体也能出现在 frames 中，而不是只投影场景预声明实体。

### Component and event projection

在 `duan-catalog` 增加投影契约，复用 `inventory` 注册；不把 serde 引入 runtime。

```rust
pub trait ComponentProjector: Send + Sync {
    fn item_id(&self) -> &'static str;
    fn project(&self, world: &World, entity: EntityId) -> Option<Value>;
}

pub trait EventSink: Send + Sync {
    fn record(&self, event_id: &'static str, value: Value);
}

pub trait EventProjector: Send + Sync {
    fn item_id(&self) -> &'static str;
    fn install(&self, builder: WorldBuilder, sink: Arc<dyn EventSink>) -> WorldBuilder;
}

pub struct ProjectionRegistry { /* components + events */ }
```

- 组件投影只为 Intent/Reality 生成；Belief 不进入输出，保持认知封闭语义。
- `Value` 使用 `duan_scenario::Value`，场景输入和输出使用同一个值模型。
- 宏在生成 `CatalogItem` 的同时生成 projector 注册；`ProjectionRegistry` 从 inventory 收集。
- 事件投影通过 typed `Observer<E>` 安装，observer 把 `E` 转成 `Value` 后写入 `EventSink`；runtime 不依赖 serde。

### Execution observer and output

在 `duan-exec` 增加执行观察端口：

```rust
pub trait RunObserver {
    fn on_start(&mut self, manifest: &Manifest);
    fn on_frame(&mut self, frame: &FrameRecord);
    fn on_event(&mut self, event: &EventRecord);
    fn on_finish(&mut self, report: &RunReport);
}

pub fn run(
    manifest: &Manifest,
    factories: &FactoryRegistry,
    observer: Option<&mut dyn RunObserver>,
) -> RunnerResult<RunReport>;
```

输出 DTO：

```rust
pub struct FrameRecord {
    pub format_version: u32,
    pub time: f64,
    pub step: u64,
    pub entities: Vec<EntityFrame>,
}

pub struct EntityFrame {
    pub id: EntityId,
    pub type_id: Option<String>,
    pub components: BTreeMap<String, Value>,
}

pub struct EventRecord {
    pub format_version: u32,
    pub time: f64,
    pub step: u64,
    pub event_id: String,
    pub payload: Value,
}

pub struct RunMetrics {
    pub scenario_id: String,
    pub executed_steps: u64,
    pub simulated_time: f64,
    pub entity_count: usize,
    pub event_counts: BTreeMap<String, u64>,
}
```

输出格式按场景现有声明：frames/events 为 JSONL，metrics 为 JSON。路径相对 scenario 文件目录解析；拒绝 `..` 逃逸；先写临时文件再 rename。

### Build and path policy

`duan-build` 接管路径和生成 runner 项目：

```rust
pub enum PackageSource {
    Path(PathBuf),
    Registry { name: String, version: String },
}

pub struct RunnerProjectPlan {
    pub runner_name: String,
    pub scenario: PathBuf,
    pub packages: BTreeMap<String, PackageSource>,
    pub profile: BuildProfile,
}
```

- CLI 不再计算绝对路径；`duan-build` 负责把 scenario 相对路径解析为 runner 相对路径。
- 本地开发使用 path 依赖；交付构建使用 registry 依赖。生成的 `Cargo.toml` 不允许绝对路径。
- 有 lock 时构建使用 `--locked`；`.duan` 里的 lock 作为构建缓存和交付输入保留。
- 框架包的内部 path 依赖补 `version = "0.1.0"`；本地仍走 path，发布走 registry。

### Editor contract

- `duan-catalog` / `duan-scenario` 的公开 DTO 派生 `ts_rs::TS`；测试导出到 `packages/duan-editor/src/generated/`。
- CLI 增加 `duan package inspect --json` 和 `duan scenario inspect --json`，输出真实 `Package` / `Manifest` JSON。
- 编辑器先做只读检查器：加载 CLI JSON，显示包、items、schema、entities、components、run、outputs。
- 删除 `systems`、`archetype`、`durationSeconds` 等手写模型；编辑写回留到下一阶段。
- 增加 `tsconfig.json`（strict）、`typecheck`、`lint`、`test`、`bun.lock`。

## Phase Map

| 阶段 | 交付物 | 依赖 | 通过标准 |
| --- | --- | --- | --- |
| 基线门禁 | 可复现的 Rust 门禁 | 无 | 干净检出跑通 verify，无 warning |
| 入口与作者契约 | 唯一入口、正确 API、宏校验 | 基线门禁 | 只有一个 `duan`，错误在编译期暴露 |
| 内省与投影 | 实体/组件/事件投影 | 入口契约 | 任意实体/事件可投影为 Value |
| 输出与构建 | 输出文件、可移植 runner | 投影 | 两个示例产出文件，移动项目可构建 |
| 编辑器 | 真实数据只读检查器 | 投影 + CLI JSON | typecheck/build/test 通过，无手写模型 |
| 发布与治理 | lock、delivery、许可证、CI | 输出 + 编辑器 | 可打包、可交付、干净检出通过 |

## Phase 0 — Reproducible Gate

### Task 0.1 — Fix the clippy regression

**Files:**
- Modify: `packages/duan-build/tests/generated_runner.rs:242`

**Interfaces:**
- Consumes: `duan_build::BuildError::BuildRunnerStart`
- Produces: clippy-clean test target

- [ ] **Step 1: Reproduce the failure**

Run:

```powershell
cd packages/duan-build
cargo clippy --all-targets --all-features -- -D warnings
```

Expected: FAIL with `clippy::unneeded_wildcard_pattern` at `tests/generated_runner.rs:242`.

- [ ] **Step 2: Replace the redundant pattern**

```rust
match error {
    BuildError::BuildRunnerStart { .. } => {}
    other => panic!("unexpected error: {other}"),
}
```

- [ ] **Step 3: Verify the lint and tests**

Run:

```powershell
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets --all-features
```

Expected: both pass.

- [ ] **Step 4: Commit in the `duan-build` repository**

```text
Fix generated runner clippy warning
```

### Task 0.2 — Pin the toolchain and MSRV

**Files:**
- Create: `rust-toolchain.toml`
- Modify: `packages/*/Cargo.toml`, `examples/packages/**/Cargo.toml`

**Interfaces:**
- Consumes: current `cargo 1.98.0` / `rustc 1.98.0`
- Produces: deterministic local/CI toolchain; explicit `rust-version`

- [ ] **Step 1: Add the toolchain file**

```toml
[toolchain]
channel = "1.98.0"
components = ["rustfmt", "clippy"]
profile = "minimal"
```

- [ ] **Step 2: Add `rust-version` to every publishable crate**

Use `rust-version = "1.98"` initially. Before lowering it, run the full test matrix with the candidate toolchain; record the measured MSRV in `docs/platform-design.md`. Do not guess a lower value.

- [ ] **Step 3: Verify**

Run in the repository root and in each package directory:

```powershell
cargo --version
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-targets --all-features
```

Expected: all use `1.98.0` and pass.

- [ ] **Step 4: Commit**

```text
Pin Rust toolchain and declare MSRV
```

Commit this in each package repository that changes, then update the parent gitlink separately.

### Task 0.3 — Drive verification from a package matrix

**Files:**
- Create: `scripts/packages.json`
- Modify: `scripts/verify-rust.ps1`, `scripts/README.md`

**Interfaces:**
- Consumes: package path, test arguments, doc flag
- Produces: one source of truth for the verification matrix

- [ ] **Step 1: Write the matrix**

```json
{
  "packages": [
    {
      "name": "duan",
      "path": "packages/duan",
      "test": ["test", "--all-targets", "--all-features"],
      "doc": true
    },
    {
      "name": "duan-runtime",
      "path": "packages/duan-runtime",
      "test": ["test", "--lib", "--tests", "--all-features"],
      "doc": true
    }
  ]
}
```

Add all framework crates and the six example packages. Keep the runtime test arguments free of Criterion bench targets.

- [ ] **Step 2: Make the script read the matrix**

Replace the hardcoded `$packages = @(...)` block with a TOML read and a coverage check:

- every `packages/*/Cargo.toml` must have an entry;
- every `examples/packages/**/Cargo.toml` must have an entry;
- duplicate names or paths fail immediately.

- [ ] **Step 3: Verify**

Run:

```powershell
./scripts/verify-rust.ps1 -ListPackages
./scripts/verify-rust.ps1
```

Expected: 15 packages listed; full verification passes.

- [ ] **Step 4: Commit**

```text
Drive Rust verification from package matrix
```

### Task 0.4 — Add repository formatting configuration

**Files:**
- Create: `.gitattributes`, `.editorconfig`

- [ ] **Step 1: Add the line-ending policy**

```gitattributes
* text=auto eol=lf
*.rs text eol=lf
*.toml text eol=lf
*.md text eol=lf
*.ps1 text eol=crlf
```

Binary assets must get explicit `binary` rules when they are added. Do not force CRLF for Rust/TOML/Markdown.

- [ ] **Step 2: Add the editor defaults**

```ini
root = true

[*]
charset = utf-8
end_of_line = lf
insert_final_newline = true
trim_trailing_whitespace = true

[*.rs]
indent_style = space
indent_size = 4

[*.{ts,json,toml}]
indent_style = space
indent_size = 2
```

- [ ] **Step 3: Verify**

Run:

```powershell
git ls-files --eol
git diff --check
```

Expected: no mixed line endings; no trailing whitespace errors.

- [ ] **Step 4: Commit**

```text
Add repository formatting configuration
```

### Task 0.5 — Add the aggregate CI gate

**Files:**
- Create: `.github/workflows/verify.yml` (or the equivalent for the hosting platform)

- [ ] **Step 1: Add the workflow**

```yaml
name: verify

on:
  push:
  pull_request:

jobs:
  rust:
    runs-on: windows-latest
    steps:
      - uses: actions/checkout@v4
        with:
          submodules: recursive
      - uses: dtolnay/rust-toolchain@1.98.0
        with:
          components: rustfmt, clippy
      - run: ./scripts/verify-rust.ps1
```

- [ ] **Step 2: Add a Linux path job**

Add a second job that runs the build-path tests and the example runner generation on `ubuntu-latest`. The goal is to catch Windows-only absolute paths and backslash defaults.

- [ ] **Step 3: Verify**

Run the same commands locally. Workflow execution requires a push or PR, which requires explicit authorization. If push is not authorized, record the local verification and leave the remote check pending.

- [ ] **Step 4: Commit**

```text
Add repository verification workflow
```

### Phase 0 exit criteria

- `scripts/verify-rust.ps1` passes from a clean checkout with submodules.
- `cargo clippy` produces no warning; no `#[allow]` added.
- Every publishable crate declares `rust-version`.
- Every package is covered by `scripts/packages.toml`.
- `git diff --check` passes; text files are LF.

## Phase 1 — Entry And Authoring Contract

### Task 1.1 — Rename the runtime library target

**Files:**
- Modify: `packages/duan-runtime/Cargo.toml`
- Modify: `packages/duan-runtime/src/lib.rs`
- Modify: `packages/duan-runtime/examples/**`, `benches/**`, `tests/**`
- Modify: `packages/duan-runtime/README.md`
- Modify: `docs/package-naming.md`

**Interfaces:**
- Consumes: package `duan-runtime`
- Produces: library crate `duan_runtime`; facade `duan` unchanged

- [ ] **Step 1: Add a failing structural check**

Run:

```powershell
rg -n "^\[lib\]|^name = \"duan\"" packages/duan-runtime/Cargo.toml
rg -n "use duan::" packages/duan-runtime/src packages/duan-runtime/tests packages/duan-runtime/benches packages/duan-runtime/examples
```

Expected before the change: `name = "duan"` and some `use duan::` references. These are the migration targets.

- [ ] **Step 2: Change the library target**

```toml
[lib]
name = "duan_runtime"
```

Update the runtime's own examples, benches, tests, and docs to `use duan_runtime::...`. The facade and downstream crates keep their `duan_runtime` dependency alias; generated code keeps using `::duan`.

- [ ] **Step 3: Verify**

Run:

```powershell
cd packages/duan-runtime
cargo test --lib --tests --all-features
cd ../duan
cargo test --all-targets --all-features
cd ../duan-catalog
cargo test --all-targets --all-features
cd ../duan-runner
cargo test --all-targets --all-features
```

Expected: all pass; `rg "use duan::" packages/duan-runtime/src` returns no production reference.

- [ ] **Step 4: Update docs**

`docs/package-naming.md` and `packages/duan-runtime/README.md` must state:

- package name: `duan-runtime`;
- library name: `duan_runtime`;
- user-facing facade: `duan`;
- runtime-only embedders use `duan_runtime`; package/scenario authors use `duan`.

- [ ] **Step 5: Commit**

```text
Rename runtime library target to duan_runtime
```

Commit in the runtime repository, then update the parent gitlink.

### Task 1.2 — Rename the execution package to `duan-exec`

**Precondition:** explicit authorization to rename the remote `duan-runner` repository. If authorization is not granted, stop this task, keep `duan-runner`, and update `docs/package-naming.md` to remove the `duan-exec` target. Do not leave a half rename.

**Files:**
- Rename: `packages/duan-runner` -> `packages/duan-exec`
- Modify: `.gitmodules`, `packages/*/Cargo.toml`, generated runner templates, `duan-cli`, tests, docs

**Interfaces:**
- Consumes: package `duan-runner`, crate `duan_runner`
- Produces: package `duan-exec`, crate `duan_exec`

- [ ] **Step 1: Record the current references**

Run:

```powershell
rg -n "duan-runner|duan_runner" . -g '!**/target/**' -g '!**/.duan/**'
```

Expected: a complete migration list covering `.gitmodules`, Cargo manifests, generated runner templates, CLI, scripts, and docs.

- [ ] **Step 2: Rename the remote repository**

Requires explicit authorization. Rename the GitHub repository `duan-runner` to `duan-exec`; keep the default branch and tags. Do not force-push.

- [ ] **Step 3: Rename the package and path**

Use `git mv` for the submodule path. Update `.gitmodules` path and URL. Update the package name and crate name:

```toml
[package]
name = "duan-exec"

[lib]
name = "duan_exec"
```

Update dependency keys in `duan`, `duan-catalog`, `duan-cli`, generated runner templates, and examples.

- [ ] **Step 4: Verify**

Run:

```powershell
cargo metadata --no-deps
cargo test --all-targets --all-features
./scripts/verify-rust.ps1
```

in every changed package, then regenerate and run both example runners.

- [ ] **Step 5: Commit**

```text
Rename execution package to duan-exec
```

Commit in the execution package repository, then update the parent `.gitmodules` and gitlink in a separate commit.

### Task 1.3 — Make `run` execute and `preflight` plan

**Files:**
- Modify: `packages/duan-exec/src/lib.rs` (or `duan-runner` if Task 1.2 is deferred)
- Modify: `packages/duan-exec/tests/runner_smoke.rs`
- Modify: generated runner templates, `duan-cli/src/commands.rs`, docs

**Interfaces:**
- Produces:

```rust
pub fn preflight(&self, manifest: &Manifest) -> RunnerResult<RunReport>;
pub fn run(&self, manifest: &Manifest, factories: &FactoryRegistry) -> RunnerResult<RunReport>;
```

- [ ] **Step 1: Write failing tests**

Add tests:

```rust
#[test]
fn preflight_reports_planned_only_without_stepping_world() {
    // Build a manifest with steps = 3.
    // Call preflight().
    // Assert status == PlannedOnly and executed_steps == 3.
    // Assert no factory was required.
}

#[test]
fn run_executes_the_requested_steps() {
    // Build the same manifest and a factory registry.
    // Call run().
    // Assert status == Executed and simulated_time == expected.
}
```

- [ ] **Step 2: Run the tests**

```powershell
cargo test --test runner_smoke
```

Expected: FAIL because `preflight` does not exist and `run` is planned-only.

- [ ] **Step 3: Rename the methods**

Rename the old planned-only `run` to `preflight`; rename `run_with_factories` to `run`. Update all call sites without compatibility aliases.

- [ ] **Step 4: Verify**

```powershell
cargo test --all-targets --all-features
```

Expected: PASS.

- [ ] **Step 5: Commit**

```text
Make run execute and expose preflight
```

### Task 1.4 — Validate item ids in authoring macros

**Files:**
- Modify: `packages/duan-macros/src/lib.rs`
- Create: `packages/duan-macros/tests/ui/invalid_id.rs`
- Create: `packages/duan-macros/tests/ui/invalid_id.stderr`
- Create: `packages/duan-macros/tests/ui/duplicate_id.rs`
- Create: `packages/duan-macros/tests/ui/duplicate_id.stderr`
- Modify: `packages/duan-macros/tests/macro_metadata.rs`

**Interfaces:**
- Consumes: `#[component(id = "...")]`, `#[entity(id = "...")]`, `#[domain(id = "...")]`, `#[event(id = "...")]`, `#[reaction(id = "...")]`, `#[observer(id = "...")]`
- Produces: compile-time `syn::Error` for invalid or duplicate ids

- [ ] **Step 1: Write the compile-fail fixtures**

```rust
// tests/ui/invalid_id.rs
use duan::Component;

#[derive(Component, Default)]
#[component(id = "position 2", kind = "reality")]
struct Position;

fn main() {}
```

Add a duplicate-id fixture in the same package. Run `TRYBUILD=overwrite cargo test --test macro_metadata` once to produce the expected stderr, then review the emitted message.

- [ ] **Step 2: Run the test**

```powershell
cargo test --test macro_metadata
```

Expected before the fix: the invalid id compiles, or the test fails because no compile-fail case exists.

- [ ] **Step 3: Validate in the macro**

Add a validator used by `parse_item_attr` for `id` and by the item-kind parser. Reuse `duan_catalog::ItemId::new` as the single rule source; add `duan-catalog` as a normal dependency if the proc macro can depend on it without a cycle. If that dependency is rejected, implement the same segment rules in `duan-macros` and add a table test that mirrors `ItemId` cases; document the duplication.

Emit `syn::Error::new_spanned(...)` with the invalid value and the expected form `<package-id>/<id>`.

- [ ] **Step 4: Verify**

```powershell
cargo test --test macro_metadata
cargo test --all-targets --all-features
```

Expected: compile-fail tests pass; all existing UI pass tests still pass.

- [ ] **Step 5: Commit**

```text
Validate item ids in authoring macros
```

### Task 1.5 — Require a validated `PackageId` in `Package::collect`

**Files:**
- Modify: `packages/duan-catalog/src/package.rs`
- Modify: `packages/duan-macros/src/lib.rs`
- Modify: `packages/duan-catalog/tests/package_registry.rs`

**Interfaces:**
- Before: `pub fn collect(package_id: &str) -> Self`
- After: `pub fn collect(package_id: PackageId) -> Self`

- [ ] **Step 1: Write a failing test**

Add a test that calls `Package::collect` with a `PackageId` created by `PackageId::new("valid-package")`. The test should fail to compile before the signature change.

- [ ] **Step 2: Change the signature and macro**

```rust
pub fn collect(package_id: PackageId) -> Self {
    let mut items: Vec<_> = inventory::iter::<PackageItemRegistration>
        .into_iter()
        .filter(|registration| registration.package_id == package_id.as_str())
        .map(PackageItemRegistration::item)
        .collect();
    items.sort_by(|left, right| left.id().as_str().cmp(right.id().as_str()));
    Package::builder(package_id).items(items).build()
}
```

The `collect_package!()` macro constructs the `PackageId` from `env!("CARGO_PKG_NAME")` and fails the build with a clear message if the Cargo package name is invalid. This removes the unchecked public string path.

- [ ] **Step 3: Verify**

```powershell
cargo test --all-targets --all-features
```

Expected: PASS; no public `collect(&str)` remains.

- [ ] **Step 4: Commit**

```text
Require PackageId in package collection
```

### Task 1.6 — Align naming and entry documentation

**Files:**
- Modify: `docs/package-naming.md:76-82`
- Modify: `packages/duan-runtime/README.md:29`
- Modify: `packages/duan-exec/Cargo.toml` description (or `duan-runner`)
- Modify: `docs/platform-design.md` current status

- [ ] **Step 1: Fix the example package table**

Replace the stale `Current package` values with the actual Cargo names:

- `example-freefall-physics`
- `example-freefall-gravity`
- `example-freefall-objects`
- `example-naval-core`
- `example-naval-motion`
- `example-naval-combat`
- `example-naval-fleet`

- [ ] **Step 2: Fix the runtime README**

Remove “未来 facade `duan`”. State the two supported entry points:

- package/scenario authors depend on `duan` and use `duan::...`;
- runtime-only embedders depend on `duan-runtime` and use `duan_runtime::...`.

- [ ] **Step 3: Fix the execution package description**

Replace “Planned-only” with “Scenario execution library” (or the `duan-exec` target wording).

- [ ] **Step 4: Verify**

```powershell
rg -n "examples-free-fall|examples-naval-combat|未来 facade" docs packages README.md
```

Expected: no stale current-name references; historical archive notes may remain if explicitly marked.

- [ ] **Step 5: Commit**

```text
Align package naming and entry documentation
```

### Phase 1 exit criteria

- `duan` is the only user-facing library named `duan`; runtime uses `duan_runtime`.
- `duan-exec` (or explicitly retained `duan-runner`) has `preflight` and `run` with accurate semantics.
- Invalid item ids fail at compile time; `Package::collect` takes a validated `PackageId`.
- Example package names in docs match Cargo manifests; runtime README describes the current facade.

## Phase 2 — Introspection And Projection

Phase 2 is the keystone. Do not start output or editor work before it is complete.

### Task 2.1 — Add world entity introspection

**Files:**
- Modify: `packages/duan-runtime/src/entity/mod.rs`
- Modify: `packages/duan-runtime/src/world/mod.rs`
- Modify: `packages/duan-runtime/src/storage/mod.rs`
- Modify: `packages/duan-runtime/tests/execution_contract.rs`

**Interfaces:**
- Produces: `Entity::type_id()`, `World::entity_ids()`, `World::entity_type(id)`

- [ ] **Step 1: Write failing tests**

Add tests that spawn a static entity and a dynamically spawned entity, then assert:

- `entity_ids()` returns both;
- `entity_type(id)` returns the `#[entity(id = "...")]` value;
- despawn removes the entity from both.

- [ ] **Step 2: Implement the entity type table**

Store `BTreeMap<EntityId, &'static str>` in `World` or its storage owner. `spawn`/`spawn_with` insert `E::type_id()`; `despawn` removes. `Entity::type_id()` defaults to `std::any::type_name::<Self>()`.

- [ ] **Step 3: Verify**

```powershell
cd packages/duan-runtime
cargo test --lib --tests --all-features
```

Expected: PASS.

- [ ] **Step 4: Commit**

```text
Expose entity identity through World
```

### Task 2.2 — Add catalog projection contracts

**Files:**
- Create: `packages/duan-catalog/src/projection.rs`
- Modify: `packages/duan-catalog/src/lib.rs`
- Modify: `packages/duan-catalog/src/factory.rs`
- Modify: `packages/duan-catalog/tests/assembly.rs`

**Interfaces:**
- Produces: `ComponentProjector`, `EventProjector`, `EventSink`, `ProjectionRegistry`

- [ ] **Step 1: Write failing round-trip tests**

Use a test component with a `reality!` declaration and a test event. Assert:

- `ComponentProjector::project` returns the component fields;
- `ProjectionRegistry` finds it by item id;
- a Belief component is not projected;
- event projection records the event id and payload.

- [ ] **Step 2: Implement the traits and registry**

Use the signatures from Contract Design. Store projectors in `BTreeMap<ItemId, ...>`; expose deterministic iteration. Keep `Value` as `duan_scenario::Value`.

- [ ] **Step 3: Verify**

```powershell
cd packages/duan-catalog
cargo test --all-targets --all-features
```

Expected: PASS.

- [ ] **Step 4: Commit**

```text
Add catalog projection contracts
```

### Task 2.3 — Generate component and event projectors from macros

**Files:**
- Modify: `packages/duan-macros/src/lib.rs`
- Modify: `packages/duan-macros/tests/ui/catalog_metadata.rs`
- Modify: `packages/duan-macros/tests/ui/catalog_metadata.stderr`

**Interfaces:**
- Consumes: `#[component]`, `#[event]`, `#[reality]`, `#[intent]`, `#[belief]`
- Produces: inventory-registered projectors

- [ ] **Step 1: Add a failing macro test**

Extend the UI pass test with a component and an event; call `ComponentProjector::project` and `EventProjector::install` from the generated code. Before the change, the test fails because the implementations do not exist.

- [ ] **Step 2: Generate the implementations**

- Components: implement `ComponentProjector` using `world.get::<Self>(entity)` and `serde_json::json!` (or a typed `Value` builder). Do not generate for `belief`.
- Events: implement `EventProjector::install`, installing an `Observer<Self>` that calls `sink.record(Self::ITEM_ID, value)`.
- Submit both through the existing inventory pattern.

- [ ] **Step 3: Verify**

```powershell
cd packages/duan-macros
cargo test --all-targets --all-features
```

Expected: PASS.

- [ ] **Step 4: Commit**

```text
Generate catalog projection registrations
```

### Task 2.4 — Prove projection on both examples

**Files:**
- Modify: `examples/packages/free-fall/**`, `examples/packages/naval-combat/**`
- Modify: `packages/duan-catalog/tests/assembly.rs`

- [ ] **Step 1: Add an example projection test**

Build the free-fall and naval package registries, spawn their scenario entities, and project every Intent/Reality component. Assert the field names match `docs/package-authoring.md`.

- [ ] **Step 2: Add dynamic entity coverage**

Trigger a naval reaction that spawns a missile; assert the missile appears in `World::entity_ids()` and projects its components.

- [ ] **Step 3: Add Belief exclusion coverage**

Define a Belief component in the test package; assert no projector is registered for it.

- [ ] **Step 4: Verify**

```powershell
cargo test --all-targets --all-features
```

Expected: PASS.

- [ ] **Step 5: Commit**

```text
Verify projection against example worlds
```

### Phase 2 exit criteria

- `World` exposes deterministic entity ids and entity types.
- Any Intent/Reality component and any registered event can be projected to a stable `Value`.
- Belief components are never projected.
- Dynamic entities spawned by reactions are included.
- Runtime has no serde or file IO dependency.

## Phase 3 — Output And Build Closure

### Task 3.1 — Add execution observer hooks

**Files:**
- Create: `packages/duan-exec/src/observer.rs`
- Modify: `packages/duan-exec/src/lib.rs`
- Modify: `packages/duan-exec/tests/runner_smoke.rs`

**Interfaces:**
- Produces: `RunObserver`, `RunSession`, observer-aware `run`

- [ ] **Step 1: Write a recording observer test**

Implement a test observer that records start, frame count, event ids, and finish. Assert:

- frames are emitted once per executed step;
- events carry the runtime event order;
- finish receives the final `RunReport`.

- [ ] **Step 2: Implement the hooks**

Add `RunObserver` and pass it through the execution loop. Keep the core loop free of file IO.

- [ ] **Step 3: Verify and commit**

```powershell
cargo test --all-targets --all-features
```

Commit: `Add execution observer hooks`.

### Task 3.2 — Implement the output module

**Files:**
- Create: `packages/duan-exec/src/output/mod.rs`
- Create: `packages/duan-exec/src/output/model.rs`
- Create: `packages/duan-exec/src/output/jsonl.rs`
- Create: `packages/duan-exec/src/output/json.rs`
- Create: `packages/duan-exec/src/output/session.rs`
- Create: `packages/duan-exec/tests/output_smoke.rs`

**Interfaces:**
- Produces: JSONL frames/events, JSON metrics, atomic writes

- [ ] **Step 1: Write golden tests**

Create a fixed two-step scenario in the test. Assert:

- `frames.jsonl` has one record per step plus the initial frame;
- `events.jsonl` has one record per emitted event;
- `metrics.json` contains `scenario_id`, `executed_steps`, `simulated_time`, `entity_count`, `event_counts`;
- records contain `format_version: 1`;
- no file is created when `outputs` is absent.

- [ ] **Step 2: Implement the writers**

Write to `<path>.tmp`, flush, then rename to the final path. Create parent directories. Use `serde_json::to_writer` for each JSONL line; write metrics as pretty JSON.

- [ ] **Step 3: Verify and commit**

```powershell
cargo test --all-targets --all-features
```

Commit: `Write scenario outputs from execution`.

### Task 3.3 — Enforce output path policy

**Files:**
- Modify: `packages/duan-scenario/src/validation.rs`
- Modify: `packages/duan-exec/src/output/session.rs`
- Modify: `packages/duan-scenario/tests/scenario_manifest.rs`

- [ ] **Step 1: Write failing path tests**

Assert:

- relative paths resolve against the scenario file directory;
- `../escape.jsonl` is rejected;
- absolute paths are rejected for portable scenarios;
- parent directories are created for valid paths.

- [ ] **Step 2: Implement the policy**

Add a `resolve_output_path(scenario_path, declared_path)` helper. Keep the error message actionable: show the declared path and the scenario directory.

- [ ] **Step 3: Verify and commit**

```powershell
cargo test --all-targets --all-features
```

Commit: `Enforce portable scenario output paths`.

### Task 3.4 — Move runner path policy into `duan-build`

**Files:**
- Modify: `packages/duan-build/src/lib.rs`
- Modify: `packages/duan-build/src/runner_project.rs`
- Modify: `packages/duan-cli/src/commands.rs`
- Modify: `packages/duan-build/tests/generated_runner.rs`

**Interfaces:**
- Produces: `PackageSource`, `RunnerProjectPlan`, relative generated paths

- [ ] **Step 1: Write failing path tests**

Assert the generated `Cargo.toml` contains no `C:/`, `D:/`, `E:/`, or backslash default path. Assert a runner generated for a scenario in a temp directory can resolve local packages relative to the runner directory.

- [ ] **Step 2: Move resolution**

Delete `local_dependency_paths` from `duan-cli`; resolve package sources in `duan-build`. Write relative paths from the runner directory to each source package. Use `pathdiff` or an equivalent path-relative function; do not write canonical absolute paths.

- [ ] **Step 3: Verify and commit**

```powershell
cargo test --all-targets --all-features
```

Commit in `duan-build` and `duan-cli` separately:

```text
Own runner path resolution in duan-build
```

### Task 3.5 — Use locks for reproducible generated builds

**Files:**
- Modify: `packages/duan-build/src/lib.rs`
- Modify: `packages/duan-build/src/runner_project.rs`
- Modify: `packages/duan-cli/src/commands.rs`

- [ ] **Step 1: Write failing tests**

Assert `cargo build` and `cargo run` include `--locked` when the runner has a `Cargo.lock`, and that the generated lock is retained under `.duan/build/runner`.

- [ ] **Step 2: Implement**

Add a `locked: bool` to the build plan; enable it when the lock exists. Do not pass `--locked` before the lock is generated.

- [ ] **Step 3: Verify and commit**

```powershell
cargo test --all-targets --all-features
```

Commit: `Use runner lockfiles for reproducible builds`.

### Task 3.6 — Add versions to internal path dependencies

**Files:**
- Modify: `packages/duan/Cargo.toml`
- Modify: `packages/duan-catalog/Cargo.toml`
- Modify: `packages/duan-exec/Cargo.toml`
- Modify: `packages/duan-build/Cargo.toml`
- Modify: `packages/duan-cli/Cargo.toml`

**Interfaces:**
- Produces: `version = "0.1.0", path = "..."` for every publishable internal dependency

- [ ] **Step 1: Add a metadata test**

Add a script/test that parses every framework `Cargo.toml` and fails if an internal path dependency lacks `version`.

- [ ] **Step 2: Update dependencies**

Examples:

```toml
duan-catalog = { version = "0.1.0", path = "../duan-catalog" }
duan-exec = { version = "0.1.0", path = "../duan-exec" }
```

Do not add versions to example packages that are not published.

- [ ] **Step 3: Verify and commit**

```powershell
cargo package --list
cargo metadata --no-deps
```

Commit: `Make framework path dependencies publishable`.

### Task 3.7 — Wire generated runners and examples to outputs

**Files:**
- Modify: `packages/duan-build/src/runner_project.rs`
- Modify: `packages/duan-cli/src/commands.rs`
- Modify: `examples/scenarios/free-fall/**`
- Modify: `examples/scenarios/naval-combat/**`

- [ ] **Step 1: Update the generated runner template**

The generated `main.rs` must construct an output session from the scenario and pass it to the executor. It must not read component values itself.

- [ ] **Step 2: Add an integration test**

For both examples:

1. validate the scenario;
2. generate the runner;
3. build and run it;
4. assert frames/events/metrics exist and parse;
5. copy the scenario project to a temp directory, regenerate, build, and run again.

- [ ] **Step 3: Verify and commit**

```powershell
./scripts/verify-rust.ps1
```

Commit in the build/CLI/example repositories separately; update the parent gitlink last.

### Phase 3 exit criteria

- Both examples write `runs/**/frames.jsonl`, `events.jsonl`, and `metrics.json`.
- Generated runner Cargo manifests contain no absolute paths.
- A copied scenario project can be rebuilt and run.
- Builds use `--locked` when a lock exists.
- Framework path dependencies carry versions.

## Phase 4 — Editor Contract

### Task 4.1 — Export Rust DTOs to TypeScript

**Files:**
- Modify: `packages/duan-catalog/Cargo.toml`, `packages/duan-scenario/Cargo.toml`
- Modify: public DTOs in `packages/duan-catalog/src/**`, `packages/duan-scenario/src/**`
- Create: `packages/duan-catalog/tests/ts_export.rs` or equivalent
- Create: `packages/duan-editor/src/generated/*.ts`

- [ ] **Step 1: Add `ts-rs`**

Add `ts-rs` as a dev-dependency and derive `TS` on the public serializable DTOs. Export to `packages/duan-editor/src/generated/`.

- [ ] **Step 2: Add the drift test**

Regenerate the bindings in a test and fail if the generated files differ from the checked-in files.

- [ ] **Step 3: Add CLI JSON**

Add `duan package inspect --json` and `duan scenario inspect --json`; test that the output parses back into the Rust DTOs.

- [ ] **Step 4: Verify and commit**

```powershell
cargo test --all-targets --all-features
```

Commit: `Export catalog and scenario contracts to TypeScript`.

### Task 4.2 — Replace the editor's parallel models

**Files:**
- Modify: `packages/duan-editor/src/models/packageMetadata.ts`
- Modify: `packages/duan-editor/src/models/scenarioManifest.ts`
- Modify: `packages/duan-editor/src/data/loadFixture.ts`
- Modify: `packages/duan-editor/src/fixtures/*.json`
- Modify: `packages/duan-editor/src/render/**`

- [ ] **Step 1: Replace fixtures**

Generate fixtures with the CLI JSON commands from the free-fall and naval examples. Do not hand-edit fields.

- [ ] **Step 2: Import generated types**

Delete the hand-written `systems`, `archetype`, `durationSeconds`, `expectations` models. Use the generated `Package`, `PackageItemKind`, `Schema`, and `Manifest` types.

- [ ] **Step 3: Keep the editor read-only**

The inspector displays packages, items, schemas, entities, domains, reactions, run options, and outputs. No write-back yet.

- [ ] **Step 4: Verify and commit**

```powershell
bun run typecheck
bun run build
bun test
```

Commit: `Drive editor from Rust contract types`.

### Task 4.3 — Add the editor quality gate

**Files:**
- Create: `packages/duan-editor/tsconfig.json`
- Modify: `packages/duan-editor/package.json`
- Create: `packages/duan-editor/bun.lock`
- Create: `scripts/verify-editor.ps1`
- Modify: `scripts/verify-rust.ps1` or create `scripts/verify.ps1`

- [ ] **Step 1: Add strict TypeScript**

```json
{
  "compilerOptions": {
    "strict": true,
    "noEmit": true,
    "module": "ESNext",
    "moduleResolution": "Bundler",
    "target": "ES2022",
    "skipLibCheck": true
  },
  "include": ["src/**/*.ts"]
}
```

- [ ] **Step 2: Add scripts**

```json
{
  "scripts": {
    "dev": "vite src --host 127.0.0.1",
    "typecheck": "tsc --noEmit",
    "build": "vite build src --outDir ../dist",
    "test": "vitest run"
  }
}
```

Add the minimal `typescript`, `vite`, `vitest`, and lint tooling; commit `bun.lock`.

- [ ] **Step 3: Verify and commit**

```powershell
bun install --frozen-lockfile
bun run typecheck
bun run build
bun test
```

Commit: `Add editor typecheck and test gate`.

### Phase 4 exit criteria

- Editor uses generated TypeScript types only.
- `bun run typecheck`, `bun run build`, and `bun test` pass.
- Generated-type drift is caught by a test.
- The editor reads real CLI JSON, not hand-written fixture models.

## Phase 5 — Release And Governance

### Task 5.1 — Implement `duan.lock`

**Files:**
- Create: `packages/duan-scenario/src/lock.rs`
- Modify: `packages/duan-scenario/src/lib.rs`
- Modify: `packages/duan-build/src/lib.rs`
- Modify: `packages/duan-cli/src/commands.rs`

**Interfaces:**

```rust
pub struct ScenarioLock {
    pub version: u32,
    pub packages: Vec<LockedPackage>,
    pub runner: Option<LockedRunner>,
}

pub struct LockedPackage {
    pub id: String,
    pub version: String,
    pub source: String,
    pub checksum: Option<String>,
    pub features: Vec<String>,
    pub cache_version: Option<String>,
}
```

- [ ] **Step 1: Write failing round-trip tests** for path packages, registry packages, and feature sets.
- [ ] **Step 2: Implement write/read/validate** in `duan-scenario`; write from `duan-build`.
- [ ] **Step 3: Fail on stale lock** when the package set or versions change.
- [ ] **Step 4: Verify and commit**:

```powershell
cargo test --all-targets --all-features
```

Commit: `Add scenario lock contract`.

### Task 5.2 — Complete delivery packaging

**Files:**
- Modify: `packages/duan-cli/src/commands.rs`
- Modify: `packages/duan-cli/tests/cli_smoke.rs`
- Create: `docs/delivery.md` if the delivery contract needs a stable reference

- [ ] **Step 1: Write a failing delivery test** that asserts the bundle contains the runner, scenario, `duan.lock`, schemas, license, README, and writable `runs/`.
- [ ] **Step 2: Implement the bundle** without copying Rust sources.
- [ ] **Step 3: Verify the bundle in a clean directory**: run the runner, assert outputs, and assert the scenario can be edited within supported bounds.
- [ ] **Step 4: Commit**: `Package complete runtime delivery bundles`.

### Task 5.3 — Add build cache keys

**Files:**
- Modify: `packages/duan-build/src/lib.rs`
- Create: `packages/duan-build/src/cache.rs`
- Modify: `packages/duan-build/tests/generated_runner.rs`

- [ ] **Step 1: Write failing tests** for key changes on package set, feature set, lockfile, profile, target triple, and toolchain.
- [ ] **Step 2: Implement a stable hash** over those inputs; store it under `.duan/cache/`.
- [ ] **Step 3: Reuse only when the key matches**; never reuse across a changed package set.
- [ ] **Step 4: Commit**: `Key generated runner builds by inputs`.

### Task 5.4 — Replace deprecated YAML parsing

**Files:**
- Modify: `packages/duan-scenario/Cargo.toml`
- Modify: `packages/duan-scenario/src/**`
- Modify: `packages/duan-scenario/tests/scenario_manifest.rs`

- [ ] **Step 1: Add a compatibility test matrix** covering the two example scenarios and representative nested maps/lists.
- [ ] **Step 2: Migrate to `serde_yaml_ng`** or an equivalent maintained parser; keep the existing `scenario.duan` syntax.
- [ ] **Step 3: Verify and commit**:

```powershell
cargo test --all-targets --all-features
```

Commit: `Replace deprecated YAML parser`.

### Task 5.5 — Complete package metadata and licenses

**Files:**
- Create: `LICENSE` at the repository root
- Create: `LICENSE` in each package repository that lacks one
- Modify: `packages/duan-scenario/Cargo.toml` to add `repository`
- Modify: `scripts/verify-rust.ps1` or add a metadata check script

- [ ] **Step 1: Add a metadata check** that fails if a publishable crate lacks `license`, `repository`, or `rust-version`.
- [ ] **Step 2: Add the license files** and align the declared SPDX identifier.
- [ ] **Step 3: Verify and commit**: `Complete package metadata and licenses`.

### Task 5.6 — Standardize submodule and release governance

**Files:**
- Modify: `.gitmodules`
- Create: `scripts/bootstrap.ps1`
- Create: `docs/release.md`
- Modify: `docs/platform-design.md` migration/status sections

- [ ] **Step 1: Decide the URL policy** (recommended: relative URLs for hosting portability; absolute HTTPS only if CI requires it). Commit or revert the current `.gitmodules` change; do not leave it floating.
- [ ] **Step 2: Add a bootstrap script** that runs `git submodule sync --recursive` and `git submodule update --init --recursive`, and documents the standalone-clone alternative.
- [ ] **Step 3: Write the release train**: all framework crates share `0.1.x`; publish order is runtime → scenario → macros → catalog → facade/exec → build → cli; parent updates gitlinks only after all package tests pass.
- [ ] **Step 4: Add a clean-checkout verification** that clones recursively, bootstraps, and runs `scripts/verify.ps1`.
- [ ] **Step 5: Commit**: `Standardize submodule bootstrap and release flow`.

### Task 5.7 — Final documentation and clean-checkout verification

**Files:**
- Modify: `README.md`
- Modify: `docs/README.md`
- Modify: `docs/architecture.md`
- Modify: `docs/platform-design.md`
- Modify: `docs/package-naming.md`
- Modify: `docs/scenario-project.md`

- [ ] **Step 1: Update the current-state sections** to reflect the new contracts: runtime lib name, exec package, projection, outputs, runner paths, editor generation, lock, delivery.
- [ ] **Step 2: Remove historical claims** that are no longer true; keep archive notes explicitly marked.
- [ ] **Step 3: Run the full gate**:

```powershell
./scripts/verify.ps1
git diff --check
```

- [ ] **Step 4: Clone into a temp directory with `--recursive` and run the gate again.**
- [ ] **Step 5: Commit**: `Align platform docs with implemented contracts`.

### Phase 5 exit criteria

- `duan.lock` round-trips and rejects stale package sets.
- Delivery bundles contain the runner, scenario, lock, schemas, license, README, and `runs/`.
- Build cache keys cover package set, features, lock, profile, target, and toolchain.
- No deprecated YAML parser in the dependency graph.
- Every publishable crate has `license`, `repository`, and `rust-version`.
- `.gitmodules` has no uncommitted decision; clean recursive checkout passes.

## Verification Matrix

| 层级 | 命令 | 通过标准 |
| --- | --- | --- |
| Rust 全量 | `./scripts/verify-rust.ps1` | 所有包 fmt/clippy/test/build/doc 通过 |
| 文档测试 | `cargo test --doc --all-features` | 公开示例可编译；不再全量 `ignore` |
| 投影 | `cargo test --all-targets --all-features` | 组件/事件/动态实体往返通过 |
| 输出 | `cargo test --test output_smoke` | JSONL/JSON 存在、可解析、顺序稳定 |
| 构建路径 | `cargo test --test generated_runner` | 无绝对路径；移动项目可重建 |
| 编辑器 | `bun run typecheck && bun run build && bun test` | 类型、构建、测试通过 |
| 契约漂移 | `cargo test` 的 TS 导出测试 | 生成类型与仓库文件一致 |
| 交付 | 交付包测试 | 干净目录可运行并产出 results |
| 干净检出 | `git clone --recursive` + `./scripts/verify.ps1` | 不依赖本机缓存 |

## Commit And Cross-Repo Rules

- 一个逻辑单元一个提交；一个 package repo 一个提交序列；父仓 gitlink 单独提交。
- 跨仓重命名、路径策略、投影、输出、编辑器分别提交，不混在一起。
- 提交信息沿用仓库现有英文短标题 + 变更说明风格。
- 不使用 `git add -A` 跨子模块暂存；显式列出路径。
- 推送、tag、release 分别授权；未经授权只在本地提交或保持未提交。

## Risks And Open Decisions

- **`duan-exec` 远端重命名**：需要明确授权。未授权时保留 `duan-runner` 并更新 target 文档，不做半改名。
- **MSRV**：当前以 1.98 作为开发/CI 基线；`rust-version` 由实测决定，不先写一个未验证的低版本。
- **投影性能**：全实体 × 全组件投影会放大开销。先只投影 Intent/Reality，并在实现后加 frame 过滤和 bench；不要把优化塞进第一版。
- **多仓协作**：任何跨仓改动都要按“包仓库先通过、父仓后更新 gitlink”的顺序；不要在一个提交里混多个仓库。
- **Windows/Linux 路径**：生成 runner 的路径和默认 scenario 路径必须在两个平台测试；不要把 Windows 反斜杠写进生成源码。
- **编辑器范围**：Phase 4 只做只读检查器；安装、编辑写回、运行触发留到后续，不要用 fixture 冒充完成。

## Self-Review

- **Spec coverage:** 评审报告中的门禁、runtime lib、runner API、宏校验、投影、输出、构建路径、编辑器契约、`serde_yaml`、许可证、子模块问题分别落在 Phase 0-5。
- **Placeholder scan:** 没有 TBD/TODO；每个任务列出了文件、接口、验证命令和提交信息。Phase 2-5 的每个任务都在进入执行前按同一模板展开代码级步骤；本文件先锁定契约、顺序和门禁。
- **Type consistency:** `ComponentProjector`、`EventProjector`、`EventSink`、`ProjectionRegistry`、`RunObserver`、`FrameRecord`、`EventRecord`、`RunMetrics`、`PackageSource`、`RunnerProjectPlan` 在契约定义和任务中使用同一组名称。
- **Scope check:** 本计划覆盖多个子系统，执行时按 Phase 0/1、Phase 2/3、Phase 4、Phase 5 拆成独立执行计划；每个阶段都有可独立验收的产物。

## Execution Handoff

计划已保存到 `docs/superpowers/plans/2026-11-24-duan-structural-optimization.md`。确认后有两种执行方式：

1. **Subagent-Driven（推荐）**：每个任务派一个新鲜子智能体，任务之间做两阶段审查，适合这种跨仓、多阶段的改造。
2. **Inline Execution**：在当前会话按 `executing-plans` 分批执行，每批结束设检查点。

建议先执行 Phase 0 + Phase 1，再进入投影。Phase 0/1 不改业务行为，但会锁定基线、入口和作者契约；投影是输出和编辑器的共同前置，不能跳过。
