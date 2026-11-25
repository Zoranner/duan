# DUAN 仓库一次性迁移实施计划

> **执行记录：** 用户要求在 `E:\Repositories\projects\Zoranner\duan-simulate` 原地执行，不创建工作树或新分支。本文下方涉及独立迁移目录、迁移分支和克隆目标仓的步骤已被该指令取代；实际结果、源提交和恢复路径记录在 `docs/repository-migration.md`。

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 把当前父仓和 9 个 package 子模块一次性收敛为 `duan` 核心 workspace 与 `duan-editor` 两个仓库，完成 workspace、crate 命名、历史导入、CI 和验收切换，不保留旧拓扑或兼容双轨。

**Architecture:** 以当前 `duan-simulate` 父仓历史为基线，在独立迁移目录创建核心仓；用 `git subtree` 导入 8 个 Rust package 仓的历史到 `crates/*`；`duan-editor` 保持独立仓库，不进入 Cargo workspace。核心仓使用一个根 workspace、一个 `Cargo.lock`、一个 toolchain、一个 CI 入口；`duan-runner` 在迁移中直接改名为 `duan-exec`。

**Tech Stack:** Rust 2021、Cargo workspace、PowerShell 5.1、Git subtree、GitHub Actions、Bun/Vite（编辑器仓，不在本计划内改造）。

**Spec:** `docs/superpowers/specs/2026-11-25-duan-repository-redesign.md`

## Global Constraints

- 一次迁移分支、一次 cutover；不产生中间可发布版本，不保留 `duan-runner`、`Runner`、`run_with_factories` 或旧 submodule 的兼容层。
- 当前 Phase 0/1 未提交改动必须先固化到各仓库的 `migration/one-shot` 分支；不 push。
- 迁移在独立目录 `E:\Repositories\projects\Zoranner\duan-core-migration` 进行；源工作区保持可回滚，直到 cutover 完成。
- 只导入 8 个 Rust package 仓；`duan-editor` 保持独立，不进入核心 workspace。
- 远端仓库重命名、归档、tag、publish 不在本计划的自动执行范围内，必须单独授权。
- 每个任务结束都要有可执行验证；不能只靠编译通过宣布完成。
- 提交按仓库和机械步骤拆分；父仓 gitlink 不再存在，核心仓使用普通目录。

## Task 1 — Freeze and preserve the current work

**Files and repositories:**
- Parent: `E:\Repositories\projects\Zoranner\duan-simulate`
- Package repos: `packages/duan`, `packages/duan-runtime`, `packages/duan-macros`, `packages/duan-catalog`, `packages/duan-scenario`, `packages/duan-runner`, `packages/duan-build`, `packages/duan-cli`
- Editor repo: `packages/duan-editor` (clean; no changes to commit)

**Interfaces:**
- Produces: a clean `migration/one-shot` branch in every source repo, plus recorded commit SHAs.

- [ ] **Step 1: Create migration branches**

In the parent and each Rust package repo:

```powershell
git switch -c migration/one-shot
git status --short --branch
```

Expected: branch is `migration/one-shot`; existing changes are visible but not staged.

- [ ] **Step 2: Commit each repo's current changes**

Use explicit paths. Do not use `git add -A` across repos.

| Repo | Suggested subject |
| --- | --- |
| parent | `Prepare one-shot workspace migration baseline` |
| `duan` | `Declare MSRV for facade package` |
| `duan-runtime` | `Rename runtime library target to duan_runtime` |
| `duan-macros` | `Validate item ids in authoring macros` |
| `duan-catalog` | `Require PackageId in package collection` |
| `duan-runner` | `Make run execute and expose preflight` |
| `duan-build` | `Fix generated runner clippy warning` |
| `duan-cli` | `Update generated runner smoke template` |
| `duan-scenario` | `Declare MSRV for scenario package` |

The parent commit must include:

- `.gitattributes`, `.editorconfig`, `rust-toolchain.toml`
- `scripts/packages.json`, `scripts/verify-rust.ps1`, `scripts/README.md`
- `.github/workflows/verify.yml`
- `README.md`, `docs/architecture.md`, `docs/package-naming.md`, `docs/platform-design.md`
- `docs/reviews/2026-11-24-工程体系评审.md`
- `docs/superpowers/plans/2026-11-24-duan-structural-optimization.md`
- `docs/superpowers/specs/2026-11-25-duan-repository-redesign.md`
- `docs/superpowers/plans/2026-11-25-duan-repository-migration.md`
- example package `Cargo.toml` `rust-version` changes
- the existing `.gitmodules` working-tree change

- [ ] **Step 3: Record the source commits**

Capture each repo's `HEAD` and branch:

```powershell
$source = "E:\Repositories\projects\Zoranner\duan-simulate"
$repos = @("duan", "duan-runtime", "duan-macros", "duan-catalog", "duan-scenario", "duan-runner", "duan-build", "duan-cli", "duan-editor")
foreach ($name in $repos) {
    $path = Join-Path $source "packages\$name"
    git -C $path rev-parse --abbrev-ref HEAD
    git -C $path rev-parse HEAD
}
```

Write the output into `docs/repository-migration.md` in the source parent (and later copy it to the target repo):

```markdown
# Repository Migration Record

| Source repo | Branch | Commit | Target |
| --- | --- | --- | --- |
| `duan` | `migration/one-shot` | HEAD printed by Task 1 Step 3 | `crates/duan` |
| `duan-runtime` | `migration/one-shot` | HEAD printed by Task 1 Step 3 | `crates/duan-runtime` |
| `duan-macros` | `migration/one-shot` | HEAD printed by Task 1 Step 3 | `crates/duan-macros` |
| `duan-catalog` | `migration/one-shot` | HEAD printed by Task 1 Step 3 | `crates/duan-catalog` |
| `duan-scenario` | `migration/one-shot` | HEAD printed by Task 1 Step 3 | `crates/duan-scenario` |
| `duan-runner` | `migration/one-shot` | HEAD printed by Task 1 Step 3 | `crates/duan-exec` |
| `duan-build` | `migration/one-shot` | HEAD printed by Task 1 Step 3 | `crates/duan-build` |
| `duan-cli` | `migration/one-shot` | HEAD printed by Task 1 Step 3 | `crates/duan-cli` |
| `duan-editor` | existing branch | HEAD printed by Task 1 Step 3 | separate `duan-editor` repo |
```

- [ ] **Step 4: Verify every source repo is clean**

```powershell
foreach ($name in $repos) {
    $path = Join-Path $source "packages\$name"
    $status = git -C $path status --porcelain
    if ($status) { throw "$name is not clean" }
}
git -C $source status --porcelain
```

Expected: no output except ignored build artifacts.

- [ ] **Step 5: Commit the migration record in the parent**

```powershell
git -C $source add docs/repository-migration.md
git -C $source commit -m "Record repository migration baseline"
```

Expected: parent commit succeeds; no push.

## Task 2 — Create the target core repository

**Files:**
- Create: `E:\Repositories\projects\Zoranner\duan-core-migration`

**Interfaces:**
- Consumes: parent `migration/one-shot`
- Produces: a clean target repository with parent history and no package submodules

- [ ] **Step 1: Clone the parent branch**

```powershell
$source = "E:\Repositories\projects\Zoranner\duan-simulate"
$target = "E:\Repositories\projects\Zoranner\duan-core-migration"
git clone --branch migration/one-shot $source $target
Set-Location $target
git status --short --branch
```

Expected: the target has the parent history and a clean tree.

- [ ] **Step 2: Remove submodule registrations**

```powershell
git rm .gitmodules
git rm --cached packages/duan packages/duan-runtime packages/duan-macros packages/duan-catalog packages/duan-scenario packages/duan-runner packages/duan-build packages/duan-cli packages/duan-editor
Get-ChildItem packages -Force | Select-Object Name
```

Expected: `packages` contains only empty/uninitialized directories. The original workspace is not touched.

- [ ] **Step 3: Remove empty package directories in the target only**

Verify the target path before deleting:

```powershell
Resolve-Path $target
Get-ChildItem $target\packages -Force | Select-Object FullName
Remove-Item -LiteralPath $target\packages -Recurse -Force
```

Expected: `$target\packages` is gone; `$source\packages` is intact.

- [ ] **Step 4: Commit the submodule removal**

```powershell
git add -A
git commit -m "Remove package submodule registrations"
```

Expected: commit succeeds; no push.

## Task 3 — Import package histories

**Files:**
- Import into `crates/duan`, `crates/duan-runtime`, `crates/duan-macros`, `crates/duan-catalog`, `crates/duan-scenario`, `crates/duan-runner`, `crates/duan-build`, `crates/duan-cli`

**Interfaces:**
- Consumes: each source repo's `migration/one-shot` branch
- Produces: a core repo with package history preserved under `crates/*`

- [ ] **Step 1: Import the facade**

```powershell
git subtree add --prefix=crates/duan $source\packages\duan migration/one-shot
```

Expected: `crates/duan` exists; the commit is a subtree merge.

- [ ] **Step 2: Import the remaining Rust package repos**

```powershell
git subtree add --prefix=crates/duan-runtime $source\packages\duan-runtime migration/one-shot
git subtree add --prefix=crates/duan-macros $source\packages\duan-macros migration/one-shot
git subtree add --prefix=crates/duan-catalog $source\packages\duan-catalog migration/one-shot
git subtree add --prefix=crates/duan-scenario $source\packages\duan-scenario migration/one-shot
git subtree add --prefix=crates/duan-runner $source\packages\duan-runner migration/one-shot
git subtree add --prefix=crates/duan-build $source\packages\duan-build migration/one-shot
git subtree add --prefix=crates/duan-cli $source\packages\duan-cli migration/one-shot
```

Do **not** import `packages/duan-editor`; it remains a separate repository.

- [ ] **Step 3: Verify history**

```powershell
git log --follow --oneline -- crates/duan-runtime/src/lib.rs | Select-Object -First 5
git log --follow --oneline -- crates/duan-catalog/src/package.rs | Select-Object -First 5
git log --follow --oneline -- crates/duan-exec/src/lib.rs 2>$null
```

Expected: the first two commands show history from the source repos; the third is empty until Task 5 renames the directory.

- [ ] **Step 4: Copy and commit the migration record**

```powershell
Copy-Item $source\docs\repository-migration.md .\docs\repository-migration.md
git add docs/repository-migration.md
git commit -m "Record package history import"
```

## Task 4 — Convert to a Cargo workspace

**Files:**
- Create: `Cargo.toml`
- Modify: every `crates/*/Cargo.toml`
- Modify: `examples/packages/**/Cargo.toml`
- Modify: `.gitignore`
- Delete: `crates/duan-cli/Cargo.lock`, per-crate `target/`

**Interfaces:**
- Produces: one workspace with 8 crates and 8 example crates; one lock and one toolchain

- [ ] **Step 1: Add the root workspace**

```toml
[workspace]
resolver = "2"
members = [
    "crates/*",
    "examples/packages/*/*",
]

[workspace.package]
version = "0.1.0"
edition = "2021"
rust-version = "1.98"
license = "MIT"
repository = "https://github.com/Zoranner/duan"

[workspace.dependencies]
duan = { path = "crates/duan", version = "0.1.0" }
duan-runtime = { path = "crates/duan-runtime", version = "0.1.0" }
duan-macros = { path = "crates/duan-macros", version = "0.1.0" }
duan-catalog = { path = "crates/duan-catalog", version = "0.1.0" }
duan-scenario = { path = "crates/duan-scenario", version = "0.1.0" }
duan-runner = { path = "crates/duan-runner", version = "0.1.0" }
duan-build = { path = "crates/duan-build", version = "0.1.0" }
```

Task 5 renames the `duan-runner` workspace dependency to `duan-exec` and adds `examples/runtime/*` to the workspace members after moving the runtime demos.

- [ ] **Step 2: Convert crate manifests**

Each publishable crate uses:

```toml
[package]
version.workspace = true
edition.workspace = true
rust-version.workspace = true
license.workspace = true
repository.workspace = true

[dependencies]
duan-runtime.workspace = true
duan-catalog.workspace = true
```

Rules:

- Remove per-crate `edition = "2021"`, `rust-version`, `license`, and `repository` values; inherit from workspace.
- Replace every internal path dependency with `.workspace = true`.
- Keep external dependencies local to the crate unless they are shared by at least two crates and belong in `[workspace.dependencies]`.
- `duan-macros` keeps its `tests/support/duan-shim` path; verify its relative path still resolves after the move.
- `duan-cli` keeps the `[[bin]] name = "duan"` target.

- [ ] **Step 3: Convert examples**

Examples are workspace members. Replace:

```toml
duan = { path = "../../../../packages/duan" }
```

with:

```toml
duan.workspace = true
```

Runtime demos use `duan-runtime.workspace = true`.

- [ ] **Step 4: Remove per-crate locks and stale build directories**

```powershell
Remove-Item -LiteralPath crates\duan-cli\Cargo.lock
$targets = @(Get-ChildItem crates -Recurse -Directory -Filter target)
$root = (Resolve-Path .).Path
$targets | Select-Object -ExpandProperty FullName
foreach ($dir in $targets) {
    if (-not $dir.FullName.StartsWith($root + "\crates\", [StringComparison]::OrdinalIgnoreCase)) {
        throw "Refusing to remove target outside crates/: $($dir.FullName)"
    }
}
foreach ($dir in $targets) {
    Remove-Item -LiteralPath $dir.FullName -Recurse -Force
}
```

Expected: only the root `Cargo.lock` remains after the first workspace build.

- [ ] **Step 5: Update `.gitignore`**

Remove the per-example `Cargo.lock` rule; keep `target/`, `.duan/`, `runs/`, logs, and temp files ignored. Do not ignore the root `Cargo.lock`.

- [ ] **Step 6: Verify metadata**

```powershell
cargo metadata --no-deps --format-version 1 | Out-Null
```

Expected: exit 0; metadata includes the 8 crates and the example crates.

- [ ] **Step 7: Commit**

```powershell
git add Cargo.toml Cargo.lock crates examples .gitignore
git commit -m "Convert core repository to Cargo workspace"
```

## Task 5 — Rename the execution crate and move runtime examples

**Files:**
- Rename: `crates/duan-runner` -> `crates/duan-exec`
- Rename: `crates/duan-runtime/examples/free_fall` -> `examples/runtime/free-fall`
- Rename: `crates/duan-runtime/examples/naval_combat` -> `examples/runtime/naval-combat`
- Modify: `crates/duan-exec/src/**`, `Cargo.toml`, tests, build templates, CLI, docs

**Interfaces:**
- Produces:

```rust
pub struct Executor { /* registry */ }
pub type ExecResult<T> = Result<T, ExecError>;
pub struct ExecError { /* ... */ }

impl Executor {
    pub fn preflight(&self, manifest: &Manifest) -> ExecResult<RunReport>;
    pub fn run(
        &self,
        manifest: &Manifest,
        factories: &FactoryRegistry,
    ) -> ExecResult<RunReport>;
}
```

- [ ] **Step 1: Rename the crate directory**

```powershell
git mv crates/duan-runner crates/duan-exec
```

- [ ] **Step 2: Rename package, crate, types, errors, and API**

- `Cargo.toml`: package `duan-exec`, lib `duan_exec`.
- Root `Cargo.toml`: rename the `duan-runner` workspace dependency to `duan-exec` and update its path.
- `src/lib.rs`: `Runner` -> `Executor`; `RunnerError` -> `ExecError`; `RunnerResult` -> `ExecResult`; delete `run_with_factories`.
- `preflight()` keeps planned-only semantics; `run()` executes with factories.
- Update `run_scenario`/`preflight_scenario` free functions to use `Executor`.
- Update all tests.

- [ ] **Step 3: Move runtime demos**

```powershell
New-Item -ItemType Directory -Path examples\runtime -Force | Out-Null
git mv crates/duan-runtime/examples/free_fall examples/runtime/free-fall
git mv crates/duan-runtime/examples/naval_combat examples/runtime/naval-combat
```

Update their `Cargo.toml` dependency paths to `duan-runtime.workspace = true` and their source imports from `duan_runtime` (already renamed).
Add `examples/runtime/*` to the root workspace members after the move.

- [ ] **Step 4: Update references**

Search and update:

```powershell
rg -n "duan-runner|duan_runner|Runner|RunnerError|RunnerResult|run_with_factories" crates examples README.md
```

Expected after edits: no matches in current code or README. Documentation is aligned separately in Task 7.

Generated runner template in `crates/duan-build/src/runner_project.rs` must use:

```rust
duan_exec::Executor::new(registry).run(&scenario, &factories)
```

- [ ] **Step 5: Verify**

```powershell
cargo test -p duan-exec --all-targets --all-features
cargo test -p duan-build --all-targets --all-features
cargo test -p duan-cli --all-targets --all-features
```

Expected: PASS.

- [ ] **Step 6: Commit**

```powershell
git add crates examples docs README.md
git commit -m "Rename execution crate to duan-exec"
```

## Task 6 — Replace the verification matrix and CI

**Files:**
- Create: `scripts/verify.ps1`
- Create: `scripts/verify-examples.ps1`
- Delete: `scripts/packages.json`
- Rewrite: `scripts/verify-rust.ps1` or remove it
- Modify: `.github/workflows/verify.yml`
- Modify: `scripts/README.md`

**Interfaces:**
- Produces: one core verification entry, one example E2E entry

- [ ] **Step 1: Add the workspace verification script**

```powershell
param()
$ErrorActionPreference = "Stop"
$repoRoot = Resolve-Path (Join-Path $PSScriptRoot "..")
Push-Location $repoRoot
try {
    cargo fmt --all -- --check
    if ($LASTEXITCODE -ne 0) { throw "cargo fmt failed" }
    cargo clippy --workspace --all-targets --all-features -- -D warnings
    if ($LASTEXITCODE -ne 0) { throw "cargo clippy failed" }
    cargo test --workspace --all-targets --all-features
    if ($LASTEXITCODE -ne 0) { throw "cargo test failed" }
    cargo doc --workspace --no-deps
    if ($LASTEXITCODE -ne 0) { throw "cargo doc failed" }
}
finally {
    Pop-Location
}
```

- [ ] **Step 2: Add the example E2E script**

The script validates both scenarios, generates and builds runners, runs them, and asserts that each run exits 0 and reports `status: Executed`:

- `free-fall`: validate → generate → build → run
- `naval-combat`: validate → generate → build → run

Use the `duan-cli` binary via `cargo run -p duan-cli -- ...`; fail on any non-zero exit or missing `Executed` status. Output file assertions (`frames.jsonl`, `events.jsonl`, `metrics.json`) belong to the output workstream and are not a migration gate.

- [ ] **Step 3: Update CI**

One core workflow:

```yaml
name: verify
on: [push, pull_request, workflow_dispatch]
jobs:
  windows:
    runs-on: windows-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with:
          toolchain: 1.98.0
          components: rustfmt, clippy
      - run: ./scripts/verify.ps1
      - run: ./scripts/verify-examples.ps1
```

The editor repo keeps its own Bun/Vite CI; it is not part of the core workspace. A Linux path job is added by the build/path workstream after generated runner paths become portable; it is not a migration gate.

- [ ] **Step 4: Verify**

```powershell
./scripts/verify.ps1
./scripts/verify-examples.ps1
```

Expected: both exit 0.

- [ ] **Step 5: Commit**

```powershell
git add scripts .github/workflows/verify.yml
git commit -m "Verify workspace and examples from one entry"
```

## Task 7 — Align documentation and repository metadata

**Files:**
- Modify: `README.md`
- Modify: `docs/README.md`
- Modify: `docs/architecture.md`
- Modify: `docs/platform-design.md`
- Modify: `docs/package-naming.md`
- Modify: `docs/scenario-project.md`
- Modify: `docs/repository-migration.md`

**Interfaces:**
- Produces: docs that describe the actual 2-repo/workspace state, with no stale submodule or `duan-runner` instructions

- [ ] **Step 1: Update the layout**

`README.md` must show:

```text
duan/
├─ crates/
├─ examples/
├─ docs/
├─ scripts/
└─ Cargo.toml
```

Remove the submodule layout and per-package repository instructions.

- [ ] **Step 2: Update naming docs**

- `docs/package-naming.md`: `duan-runner` is gone; `duan-exec` is current.
- Remove the deferred rename note.
- Keep the runtime package/lib distinction: package `duan-runtime`, lib `duan_runtime`.

- [ ] **Step 3: Update platform and architecture docs**

- Replace “root is not a workspace” with “the core repository is one Cargo workspace”.
- Describe one lock/toolchain/CI.
- Keep the editor as a separate repository with generated TypeScript types.
- Update the current implementation status to match the workspace.

- [ ] **Step 4: Update the migration record**

`docs/repository-migration.md` must list every source repo, source SHA, target path, and archival status. Mark the editor as a separate repo, not imported.

- [ ] **Step 5: Verify**

```powershell
rg -n "git submodule|packages/duan-runtime|duan-runner|run_with_factories|root.*not.*workspace" README.md docs -g '!docs/archive/**'
```

Expected: no stale current instructions. Historical archive notes may remain if explicitly marked.

- [ ] **Step 6: Commit**

```powershell
git add README.md docs
git commit -m "Align docs with workspace and duan-exec"
```

## Task 8 — Full verification and cutover

**Files:**
- No source changes expected unless verification finds a defect.

**Interfaces:**
- Produces: a verified target repo ready for remote cutover

- [ ] **Step 1: Run the full gate from a clean tree**

```powershell
git status --short
./scripts/verify.ps1
./scripts/verify-examples.ps1
```

Expected: clean tree; both scripts exit 0.

- [ ] **Step 2: Verify packaging**

```powershell
$crates = @("duan-runtime", "duan-scenario", "duan-macros", "duan-catalog", "duan", "duan-exec", "duan-build", "duan-cli")
foreach ($crate in $crates) {
    cargo package -p $crate --allow-dirty
    if ($LASTEXITCODE -ne 0) { throw "package failed: $crate" }
}
```

Expected: every publishable crate packages with path+version dependencies.

- [ ] **Step 3: Verify a clean clone**

```powershell
$target = "E:\Repositories\projects\Zoranner\duan-core-migration"
$clean = "E:\Repositories\projects\Zoranner\duan-core-verify"
git clone $target $clean
Set-Location $clean
./scripts/verify.ps1
./scripts/verify-examples.ps1
```

Expected: both pass without relying on the original working tree.

- [ ] **Step 4: Verify history**

```powershell
git log --follow --oneline -- crates/duan-runtime/src/lib.rs | Select-Object -First 3
git log --follow --oneline -- crates/duan-catalog/src/package.rs | Select-Object -First 3
git log --follow --oneline -- crates/duan-exec/src/lib.rs | Select-Object -First 3
```

Expected: source history is visible.

- [ ] **Step 5: Cutover checklist**

These actions require separate authorization and are not executed by this plan:

- rename/archive the old remote repos and redirect links;
- choose and rename the core remote to `duan` or `duan-platform`;
- push the migration branch and tags;
- publish crates to the private registry;
- archive `duan-simulate` and the 8 imported package repos;
- keep `duan-editor` as the separate editor repo.

The local migration is complete only after Steps 1-4 pass. The repository migration is complete only after the cutover actions are authorized and finished.

## Final acceptance checklist

- [ ] Two active repos: `duan` (or `duan-platform`) and `duan-editor`.
- [ ] Core repo has one `Cargo.toml` workspace, one `Cargo.lock`, one `rust-toolchain.toml`.
- [ ] 8 crates and 8 example crates are workspace members.
- [ ] No `.gitmodules`, `packages/*` submodules, `duan-runner`, `Runner`, `RunnerError`, `RunnerResult`, or `run_with_factories`.
- [ ] `cargo fmt`, `cargo clippy --workspace`, `cargo test --workspace`, and `cargo doc --workspace` pass.
- [ ] Both scenario examples generate, build, run, and report `Executed`; output file assertions remain in the output workstream.
- [ ] Every public crate packages with path+version dependencies.
- [ ] A clean clone passes the full gate.
- [ ] Git history for every imported crate is traceable.
- [ ] `duan-editor` remains independent and its Bun/Vite checks pass.
