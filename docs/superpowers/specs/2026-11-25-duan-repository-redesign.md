# DUAN 仓库与 Workspace 重构设计

> 公开包边界和 CLI 拓扑已由 [`2026-11-25-duan-library-surface-design.md`](2026-11-25-duan-library-surface-design.md) 取代。本文关于仓库、workspace、工具链和历史导入的决策继续有效；文中的 8 crate 目标只代表仓库迁移阶段，不再代表最终发布边界。

## 状态

- 日期：2026-11-25
- 状态：已实施。迁移在 `duan-simulate` 原地执行；远端重命名、归档、推送和发布未执行
- 范围：仓库拓扑、Cargo workspace、crate 命名、锁/工具链/CI、迁移方式
- 不在本次范围：投影、输出、编辑器功能重写；这些在仓库重构完成后按各自契约推进
- 本设计替代 `docs/superpowers/plans/2026-11-24-duan-structural-optimization.md` 中的仓库拓扑决策（根 workspace、`duan-exec` 延后、逐包子模块）
- 最终公开 package 和 CLI 设计以 `2026-11-25-duan-library-surface-design.md` 为准

## 结论

把当前 9 个 package 子模块和父仓收敛为 **2 个仓库**：

| 仓库 | 内容 | 说明 |
| --- | --- | --- |
| `duan` | 一个 Rust Cargo workspace，包含 8 个 crate；`examples/`、`docs/`、`scripts/`、`fixtures/` | 核心平台仓，统一锁、工具链和 CI |
| `duan-editor` | Bun/Vite 应用，包名 `@duan/editor` | 独立技术栈和发布节奏，只消费核心仓生成的 TypeScript 契约 |

核心判断：当前 9 个仓库的协作成本已经大于边界收益。facade、runtime、macros、catalog、scenario、exec、build、cli 共享同一套 authoring/runtime/scenario 契约，跨 crate 改动频繁；把它们放进一个 workspace，仍然保留独立 Cargo package 和独立发布能力。只有编辑器因为技术栈和发布节奏不同，继续独立。

## 目标

- 消除 package 子模块和父仓 gitlink 更新。
- 一个 Rust workspace、一个 `Cargo.lock`、一个 `rust-toolchain.toml`、一个 CI 入口。
- 保留 crate 级 API、依赖方向和独立发布能力。
- 一次迁移到最终拓扑，不保留旧仓库、旧 crate 名、旧 API 或兼容双轨。
- 保留各仓库 Git 历史，可追溯每个 crate 的来源。
- 核心仓与编辑器仓之间只保留一份契约：Rust DTO 生成的 TypeScript 类型。

## 非目标

- 不在这次迁移里实现投影、输出、observer、编辑器写回或 delivery。
- 不把编辑器改成 Cargo crate，也不把 Bun/Vite 依赖放进 Rust workspace。
- 不引入新的 repository 服务、schema 仓库或 SDK 仓库。
- 不保留 `duan-runner` 的旧名称、`Runner` 的旧类型或 `run_with_factories` 的兼容别名。
- 不在迁移 PR 中顺手重写业务行为；失败时必须能区分“迁移问题”和“功能问题”。

## 当前状态

以下记录迁移前的基线，仅用于说明为什么需要这次重构。

- 父仓 `duan-simulate` 管理 9 个 package 子模块、6 个 example package、2 个 scenario 项目、docs 和 scripts。
- 父仓没有根 Cargo workspace；`scripts/verify-rust.ps1` 通过手写矩阵逐包执行。
- 已完成的 Phase 0/1 改动尚未提交：clippy 修复、toolchain、包矩阵、runtime lib 改名、runner API 改名、宏校验、文档同步。
- 父仓 `.gitmodules` 有未提交的 URL 改动；本地 package 目录是独立 clone，不是标准 submodule 布局。
- 这些未提交改动必须先固化，迁移不能从脏工作树直接开始。

## 目标仓库

### 核心仓 `duan`

首选仓库名是 `duan`。当前 `Zoranner/duan` 是 facade 子仓库，迁移时把 facade 历史导入核心仓的 `crates/duan`，然后释放或归档旧 facade 仓库名。

如果组织流程不允许释放 `Zoranner/duan`，核心仓使用 `duan-platform`，facade crate 仍叫 `duan`，放在 `crates/duan`。这是唯一的命名回退，不改变目录和 crate 方案。

目录：

```text
duan/
├─ Cargo.toml
├─ Cargo.lock
├─ rust-toolchain.toml
├─ .gitattributes
├─ .editorconfig
├─ crates/
│  ├─ duan/                   # facade
│  ├─ duan-runtime/
│  ├─ duan-macros/
│  ├─ duan-catalog/
│  ├─ duan-scenario/
│  ├─ duan-exec/              # 原 duan-runner
│  ├─ duan-build/
│  └─ duan-cli/               # binary: duan
├─ examples/
│  ├─ packages/
│  │  ├─ free-fall/
│  │  └─ naval-combat/
│  ├─ scenarios/
│  │  ├─ free-fall/
│  │  └─ naval-combat/
│  └─ runtime/
│     ├─ free-fall/
│     └─ naval-combat/
├─ docs/
├─ scripts/
├─ .github/
└─ fixtures/
```

`examples/runtime/` 接收当前 `crates/duan-runtime/examples/` 下的两个独立演示 crate；它们和 scenario 示例分开，避免“运行时演示”和“场景装配”混在一起。

### 编辑器仓 `duan-editor`

保持独立仓库，仓库名 `duan-editor`，包名 `@duan/editor`。如果未来它发展成完整工作台，再评估 `duan-studio` 产品名；当前不为了品牌提前改名。

```text
duan-editor/
├─ package.json
├─ bun.lock
├─ tsconfig.json
└─ src/
   ├─ generated/              # 从核心仓 Rust DTO 生成
   ├─ models/                 # 仅 UI 自己的模型
   └─ ...
```

编辑器只依赖核心仓输出的 JSON 契约，不通过 Cargo path 依赖 Rust crate。生成工具沿用已确认的 `ts-rs` 方向。

## 目标 crate 与依赖

| crate/包 | 目标 | 依赖 |
| --- | --- | --- |
| `duan` | 用户 facade | `duan-runtime`、`duan-macros`、`duan-catalog` |
| `duan-runtime` | 热运行时，lib 名 `duan_runtime` | `ordered-float` |
| `duan-macros` | proc macro | `syn`、`quote`、`proc-macro2`；不依赖 runtime/catalog |
| `duan-catalog` | metadata/schema/registry/assembly | `duan-runtime`、`duan-scenario`、serde、toml、inventory |
| `duan-scenario` | manifest 解析与校验 | serde、YAML parser、thiserror |
| `duan-exec` | 执行库，原 `duan-runner` | `duan-runtime`、`duan-catalog`、`duan-scenario`、thiserror |
| `duan-build` | runner 项目/路径/构建 | `duan-catalog`、`duan-scenario` |
| `duan-cli` | CLI，binary `duan` | `duan-build`、`duan-catalog`、`duan-scenario`、clap |
| `@duan/editor` | 编辑器应用 | 生成的 TS 契约；不依赖 Cargo |

依赖方向保持单向，不允许 runtime 依赖平台层，不允许 catalog 依赖 exec/build/cli，不允许 cli 承载业务规则。

`duan-exec` 的公开 API 在迁移时一次改到位：

```rust
pub struct Executor { /* registry */ }

impl Executor {
    pub fn preflight(&self, manifest: &Manifest) -> ExecResult<RunReport>;
    pub fn run(
        &self,
        manifest: &Manifest,
        factories: &FactoryRegistry,
    ) -> ExecResult<RunReport>;
}
```

`Runner`、`RunnerError`、`RunnerResult`、`run_with_factories` 和 `duan-runner` 在最终状态中不存在；错误类型改为 `ExecError` / `ExecResult`。生成 runner 模板统一改为 `duan_exec::Executor::new(registry).run(&scenario, &factories)`。

## Workspace 配置

根 `Cargo.toml`：

```toml
[workspace]
resolver = "2"
members = [
    "crates/*",
    "examples/packages/*/*",
    "examples/runtime/*",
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
duan-exec = { path = "crates/duan-exec", version = "0.1.0" }
duan-build = { path = "crates/duan-build", version = "0.1.0" }
```

规则：

- 各 crate 的 `version`、`edition`、`rust-version`、`license`、`repository` 使用 `workspace = true`。
- 内部依赖使用 `workspace = true`；workspace 依赖同时保留 `path` 和 `version`，本地走 path，发布走 registry。
- 只有一个根 `Cargo.lock`；删除各 crate 的锁文件和 `target/`。
- 只有一个根 `rust-toolchain.toml`；不再逐包配置工具链。
- `examples/scenarios/*` 不是 Cargo package；生成的 `.duan/build/runner` 不进入 workspace members。
- 编辑器不在 Cargo workspace 内；它的 TypeScript 类型由核心仓导出。

## 一次到位迁移

“一次到位”指一次迁移分支、一次切换、最终只保留目标结构；不产生中间可发布版本，不保留兼容双轨。以下步骤是同一分支内的机械顺序，不是分阶段发布。

### 前置条件

1. 当前未提交的 Phase 0/1 改动必须先固化：提交到迁移分支，或导出 patch 备份。没有这一步，不开始迁移。
2. 旧仓库在迁移完成前保持只读和完整，作为恢复来源；不在迁移过程中删除。
3. 远端仓库重命名、归档、tag、publish 需要单独授权；代码迁移可以先在本地完成。

### 迁移步骤

1. **建立迁移基线**
   记录父仓和 9 个 package 仓的当前 commit SHA，写入 `docs/repository-migration.md`。

2. **从父仓历史创建核心仓**
   以 `duan-simulate` 当前历史为基准创建迁移分支，保留 docs/examples/scripts 历史。临时目录可以使用 `duan-platform`，最终仓库名在 cutover 时确定。

3. **导入 package 历史**
   对每个 package 仓使用 `git subtree add --prefix=crates/<name> <repo> master`，或用 `git filter-repo --to-subdirectory-filter crates/<name>` 后合并。禁止直接复制文件丢历史。
   导入后删除 `.gitmodules`、submodule 注册和旧 `packages/` 目录。

4. **整理目录**
   把 `crates/duan-runner` 改名为 `crates/duan-exec`；把 `crates/duan-runtime/examples/*` 移到 `examples/runtime/*`；保持 scenario 示例和 example package 的现有目录。

5. **转换为 workspace**
   添加根 `Cargo.toml`、`[workspace.package]`、`[workspace.dependencies]`；把各 crate manifest 改为 workspace 继承；更新所有 path 依赖；删除子 crate 锁文件。

6. **完成 crate/API 重命名**
   `duan-runner` → `duan-exec`；`Runner` → `Executor`；`RunnerError` / `RunnerResult` → `ExecError` / `ExecResult`；删除 `run_with_factories`；同步 generated runner、build、cli、tests、docs。所有旧引用一次清掉，不保留 alias。

7. **收口 CI 和脚本**
   删除 `scripts/packages.json` 逐包矩阵；CI 改为 workspace 级 fmt/clippy/test/doc；保留一个 `scripts/verify.ps1` 跑示例 E2E 和编辑器检查。CI 需要一个 Windows job 和一个 Linux path job。

8. **收口编辑器契约**
   在核心仓为 catalog/scenario DTO 生成 TypeScript；`duan-editor` 提交生成文件并加漂移检查；删除手写重复模型。

9. **全量验证**
   在干净 clone 上执行验收命令；通过后再切换 tag/publish/archive。

### 历史保留

- 每个 crate 的 `git log --follow` 必须能追溯到原仓库历史。
- `docs/repository-migration.md` 记录源仓库、导入 commit SHA、目标路径和导入日期。
- 旧仓库在 cutover 后归档或重定向，不删除；外部链接至少保留一个版本的跳转。

### 远端切换

- 首选：核心仓最终名为 `duan`。需要先释放当前 facade 仓库名，把旧 facade 归档/重命名，再把核心仓改名为 `duan`。
- 回退：核心仓最终名为 `duan-platform`，facade crate 仍在 `crates/duan`；旧 facade 仓库归档。
- `duan-editor` 保持原名。
- 远端重命名/归档/发布必须单独授权；在这些动作完成前，迁移分支可以完全本地验证。

## 验收标准

- 最终只有 `duan`（或 `duan-platform`）和 `duan-editor` 两个活跃仓库。
- 根目录没有 `.gitmodules`，没有 `packages/*` 子模块目录。
- 只有一个 `Cargo.lock`、一个 `rust-toolchain.toml`、一个根 CI 入口。
- `cargo fmt --all -- --check` 通过。
- `cargo clippy --workspace --all-targets --all-features -- -D warnings` 通过。
- `cargo test --workspace --all-targets --all-features` 通过。
- `cargo doc --workspace --no-deps` 通过。
- free-fall 和 naval-combat 都能 generate/build/run。
- 每个可发布 crate 都能 `cargo package`；内部依赖同时有 path 和 version。
- `duan-editor` 的 `bun run typecheck`、`bun run build`、`bun test` 通过，生成类型无漂移。
- 代码中不再出现 `duan-runner`、`Runner`/`RunnerError`/`RunnerResult`、`run_with_factories` 或逐包矩阵。
- 干净 clone + `scripts/verify.ps1` 通过，不依赖本机缓存或未提交文件。

## 风险与缓解

| 风险 | 缓解 |
| --- | --- |
| 当前未提交改动丢失 | 迁移前提交到迁移分支或导出 patch；迁移从干净树开始 |
| subtree 导入冲突 | 每个仓库单独导入并立即验证 `git log --follow`；失败时保留旧仓回滚 |
| path 依赖漏改 | 用 workspace 依赖统一替换，`cargo metadata`/`cargo package` 校验 |
| examples 路径错乱 | 迁移后先跑两个 scenario 的 generate/build/run，再跑 runtime demo |
| CI 权限/私服凭据 | 凭据只放 CI secret；仓库不提交 token 或 registry 配置 |
| 远端重命名破坏链接 | 先归档/重定向，再切换；外部链接至少保留一个版本 |
| 一次 PR 过大 | 同一分支内按“导入、workspace、重命名、CI/docs”机械提交，方便 review；不分阶段发布 |

## 被替代的决定

- 原计划“父仓不是 Cargo workspace”被本设计替代：核心仓改为单一 workspace。
- 原计划“`duan-exec` 重命名延后”被本设计替代：在 monorepo 内一次完成。
- 原计划“逐包验证矩阵”被本设计替代：workspace 级命令 + 示例 E2E。
- 原计划“保留 9 个 package 子模块”被本设计替代：导入历史后归档旧仓。

## 待确认

- 核心仓最终名用 `duan` 还是 `duan-platform`（取决于能否释放现有 `Zoranner/duan`）。
- 是否授权在 cutover 阶段重命名/归档旧远端仓库、推送迁移分支、打 tag 和发布。
- 当前未提交改动是提交到迁移分支，还是先导出 patch 备份。

## 完成定义

迁移分支合并、全量验收通过、旧仓库归档/重定向完成，且后续开发只在新 `duan` workspace 和 `duan-editor` 中进行，才算完成。
