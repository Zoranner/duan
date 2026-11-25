# DUAN 公开库与命令行设计

## 状态

- 日期：2026-11-25
- 状态：已实施
- 范围：公开 Cargo package 边界、`duan` feature 模型、`duan-macros` 边界、动作优先 CLI、runner 产物和发布模型
- 不在本次范围：仿真业务规则、投影/输出工作流、编辑器功能、远端仓库切换和实际发布
- 本设计取代 `2026-11-25-duan-repository-redesign.md` 中关于公开包数量和 CLI 拓扑的部分；仓库、workspace、工具链和历史导入决策继续有效
- 当前代码已按本设计迁移；验证覆盖默认 feature、四个微操配置、两个示例场景和统一门禁

## 结论

核心框架只保留 3 个可发布 Cargo package：

| Package | 定位 | 用户是否直接依赖 |
| --- | --- | --- |
| `duan` | 唯一公开库 | 是 |
| `duan-macros` | 内部 proc-macro 实现 | 否 |
| `duan-cli` | 薄命令行包装 | 否 |

`examples/packages/*` 和 `examples/runtime/*` 继续作为 workspace member，但它们是示例包，保持 `publish = false`，不属于对外发布边界。

用户项目只需要：

```toml
[dependencies]
duan = "0.1"
```

日常命令使用动作优先语法：

```text
duan validate <scenario>
duan generate <scenario>
duan build <scenario>
duan run <scenario>
duan inspect <package>
duan deliver <scenario> --runner-binary <path> --out <dir>
```

`runner` 只表示从 scenario 生成的独立执行工程/程序，不作为库模块名或 CLI 命令分组。

## 设计原则

1. **一个公开库入口。** 用户不需要理解 `duan-runtime`、`duan-catalog`、`duan-scenario`、`duan-exec`、`duan-build`。
2. **能力用 feature 表达，不用公开 crate 表达。** 微操通过 `default-features = false` 和 feature 组合完成。
3. **CLI 表达动作，库表达能力。** CLI 不镜像库模块树，不使用 `scenario`、`runner`、`package` 作为命令分组。
4. **runner 是产物，不是能力。** `execution` 是库能力，`runner` 是生成出来的可执行工程。
5. **内部包只承担 Cargo 必须的边界。** `duan-macros` 独立只因为 proc-macro 限制，不构成第二个产品入口。
6. **不保留兼容双轨。** 0.1 阶段直接替换旧命令和旧包名，不提供别名。

## 目标仓库结构

```text
duan-simulate/
├─ Cargo.toml
├─ Cargo.lock
├─ rust-toolchain.toml
├─ crates/
│  ├─ duan/
│  │  ├─ Cargo.toml
│  │  └─ src/
│  │     ├─ lib.rs
│  │     ├─ runtime/
│  │     ├─ scenario/
│  │     ├─ packages/
│  │     └─ execution/
│  ├─ duan-macros/
│  │  ├─ Cargo.toml
│  │  └─ src/
│  │     └─ lib.rs
│  └─ duan-cli/
│     ├─ Cargo.toml
│     └─ src/
│        ├─ main.rs
│        ├─ cli.rs
│        ├─ commands/
│        └─ build/
├─ examples/
│  ├─ packages/
│  ├─ scenarios/
│  └─ runtime/
├─ docs/
├─ scripts/
└─ .github/
```

现有 crate 的目标映射：

| 当前 crate | 目标位置 |
| --- | --- |
| `duan-runtime` | `crates/duan/src/runtime/` |
| `duan-scenario` | `crates/duan/src/scenario/` |
| `duan-catalog` | `crates/duan/src/packages/` |
| `duan-exec` | `crates/duan/src/execution/` |
| `duan-build` | `crates/duan-cli/src/build/` |
| `duan` | 保留为 `crates/duan/` 的公开库 |
| `duan-macros` | 保留为 `crates/duan-macros/`，收紧边界 |
| `duan-cli` | 保留为 `crates/duan-cli/` 的命令行包装 |

## `duan` 公开能力

```text
duan::runtime       仿真内核
duan::scenario      场景文件解析与校验
duan::packages      package、schema、registry、factory、装配计划
duan::execution     场景装配和执行
```

宏通过根路径导出：

```rust
use duan::{Component, Event, World, Entity, Domain};
```

执行入口：

```rust
use duan::execution::{ExecutionReport, Executor};

let report = Executor::new(registry)
    .execute(&scenario, &factories)?;
```

执行层类型统一为：

```text
Executor
ExecutionReport
ExecutionStatus
Executor::execute()
Executor::preflight()
```

`RunOptions` 继续表示 scenario 中的 `run` 配置，因为它是输入模型，不是执行层类型。

## Feature 模型

`runtime` 是基础层，始终编译：

```toml
[features]
default = ["macros", "scenario", "packages", "execution"]

macros = ["dep:duan-macros"]
scenario = []
packages = ["scenario"]
execution = ["packages", "scenario"]
```

依赖关系：

```text
runtime          基础层，无 feature
scenario         输入层
packages         -> scenario
execution        -> packages + scenario
macros           独立编译期能力
```

`default` 中重复列出 `scenario` 和 `packages` 是刻意的，让完整能力集在清单中直接可见；Cargo 会对 feature 去重。

### 使用配置

完整平台：

```toml
[dependencies]
duan = "0.1"
```

只使用运行时内核：

```toml
[dependencies]
duan = { version = "0.1", default-features = false }
```

写业务包：

```toml
[dependencies]
duan = {
    version = "0.1",
    default-features = false,
    features = ["macros", "packages"]
}
```

只解析和校验 scenario：

```toml
[dependencies]
duan = {
    version = "0.1",
    default-features = false,
    features = ["scenario"]
}
```

运行 scenario：

```toml
[dependencies]
duan = {
    version = "0.1",
    default-features = false,
    features = ["execution"]
}
```

只开 `scenario` 时仍会编译 runtime 基础代码。这是有意取舍，避免出现空 crate 和无意义能力组合。

## `duan-macros` 边界

`duan-macros` 是纯 proc-macro package。公开 API 只有宏入口：

```text
#[proc_macro_derive(Component)]
#[proc_macro_derive(Event)]
#[proc_macro_attribute] component
#[proc_macro_attribute] event
#[proc_macro_attribute] entity
#[proc_macro_attribute] domain
#[proc_macro_attribute] reaction
#[proc_macro_attribute] observer
```

TokenStream 解析、参数结构、字段校验、代码生成和错误构造都是宏实现的一部分。它们可以是私有 helper、struct 或 enum，但不是第二个公共 API，也不是运行时能力。

以下内容禁止放进 `duan-macros`：

- `World`、`Entity`、`Domain` 等运行时类型。
- `Package`、`Registry`、`Schema` 等 package 系统类型。
- scenario 解析和校验。
- `Executor` 或任何执行逻辑。

宏可以生成引用 `duan::runtime`、`duan::packages` 的代码，但不能实现这些能力。测试专用 shim 不进入发布包。

`duan-macros` 必须作为独立 Cargo package 存在，因为一个 crate 不能同时是普通库和 `proc-macro = true`。它不是用户入口，但 `duan` 的 `macros` feature 依赖它，因此发布 `duan` 时必须先发布 `duan-macros`。

## `duan-cli` 设计

CLI 采用动作优先：

```text
duan validate   <scenario>
duan generate   <scenario> [--runner-dir <dir>] [--registry-name <name>] [--registry-index <index>]
duan build      <scenario> [--runner-dir <dir>] [--release]
duan run        <scenario> [--runner-dir <dir>] [--release]
duan inspect    <package>
duan deliver    <scenario> --runner-binary <path> --out <dir>
```

默认 runner 目录：

```text
<scenario-dir>/.duan/build/runner
```

### 命令语义

| 命令 | 行为 | 是否要求已有 runner |
| --- | --- | --- |
| `validate` | 解析并校验 scenario | 否 |
| `generate` | 生成 runner Cargo 工程 | 否 |
| `build` | 编译 runner | 是 |
| `run` | 执行 runner，必要时由 Cargo 编译 | 是 |
| `inspect` | 读取 package 元数据和 schema | 否 |
| `deliver` | 复制 runner、scenario 和运行目录 | 否 |

`build` 和 `run` 不隐式执行 `generate`。runner 不存在时直接报错，并提示先运行 `duan generate <scenario>`。这样可以避免覆盖生成物，也避免在 package set 变化后静默使用过期 runner。

### 命令迁移

| 当前命令 | 目标命令 |
| --- | --- |
| `duan scenario validate` | `duan validate` |
| `duan runner generate` | `duan generate` |
| `duan runner build` | `duan build` |
| `duan package inspect` | `duan inspect` |
| `duan run <runner-dir> <scenario>` | `duan run <scenario>` |
| `duan deliver` | 保持动作语义，参数改为 `--runner-binary` |

不保留旧命令别名。

### CLI 内部结构

```text
crates/duan-cli/src/
├─ main.rs
├─ lib.rs
├─ commands.rs
├─ error.rs
└─ build/
   ├─ mod.rs
   └─ runner_project.rs
```

CLI 依赖：

```toml
[dependencies]
duan = {
    version = "0.1",
    default-features = false,
    features = ["packages", "scenario"]
}
```

CLI 不需要 `macros`，也不在自身进程里执行 World。`run` 通过 Cargo 启动生成的 runner。

## Runner 产物

`runner` 是从 scenario 生成的独立 Rust 工程和可执行程序：

```text
.duan/build/runner/
├─ Cargo.toml
├─ .cargo/config.toml
└─ src/main.rs
```

runner 固定静态链接一组 package。它可以运行该 package 集合支持的 scenario，但不能加载集合之外的新包。改变 package set 后必须重新生成并构建 runner。

生成的 `Cargo.toml` 只依赖 `duan` 和业务 package crate：

```toml
[dependencies]
duan = {
    version = "0.1",
    default-features = false,
    features = ["execution"]
}

your-package = { ... }
```

生成的 `main.rs` 结构：

```rust
use duan::execution::Executor;
use duan::scenario::load_from_path;

let scenario = load_from_path(&scenario_path)?;

let registry = duan::packages::Registry::new()
    .install(your_package::package())?;

let factories = your_package::register_factories(
    duan::packages::FactoryRegistry::new(),
)?;

let report = Executor::new(registry)
    .execute(&scenario, &factories)?;

println!("{report:?}");
```

目录名保持 `runner`，不使用 `scenario-runner`。`runner` 的含义由文档固定为“生成的执行工程/程序”，并始终放在 `.duan/build/runner` 下。

## 发布模型

Registry 中只有 3 个包：

```text
duan-macros   内部依赖，必须发布，但不宣传
duan          唯一公开库
duan-cli      可选安装包
```

发布顺序：

```text
duan-macros
  ↓
duan
  ↓
duan-cli
```

用户项目：

```toml
[dependencies]
duan = { version = "0.1", registry = "duan-private" }
```

命令行：

```powershell
cargo install duan-cli --registry duan-private
```

发布前必须确定可写 registry 的名称、索引地址和 token。当前机器配置中的 `cargo-group` 是拉取源替换，不足以作为 `cargo publish --registry` 的目标。

`duan-macros` 与 `duan` 使用同一版本线，不单独维护发布说明。

## 迁移步骤

1. 把 `duan-runtime` 代码移到 `crates/duan/src/runtime/`。
2. 把 `duan-scenario` 代码移到 `crates/duan/src/scenario/`。
3. 把 `duan-catalog` 代码移到 `crates/duan/src/packages/`。
4. 把 `duan-exec` 代码移到 `crates/duan/src/execution/`。
5. 把 `duan-build` 的 runner 生成和 Cargo 构建逻辑移到 `crates/duan-cli/src/build/`。
6. 在 `duan` 中建立 feature gate 和根级重导出，删除旧 crate。
7. 把执行 API 统一为 `Executor`、`ExecutionReport`、`ExecutionStatus`、`execute()`。
8. 更新生成的 runner 模板，使其只依赖 `duan` 和业务包。
9. 把 CLI 改为动作优先命令，删除旧的嵌套命令枚举。
10. 更新示例、测试、脚本、README、架构和命名文档。
11. 验证 feature 组合、两个场景的完整链路和 package 产物。

所有文件移动使用版本控制可追踪的移动方式，不通过复制重建源码。

## 验收标准

- `crates/` 下只有 `duan`、`duan-macros`、`duan-cli` 三个框架 package；示例 crate 保持 `publish = false`。
- 用户项目只声明 `duan` 一个 DUAN 依赖。
- `duan` 默认 feature 构建通过。
- `default-features = false` 的 runtime-only 构建通过。
- `macros + packages`、`scenario`、`execution` 独立构建通过。
- `duan validate/generate/build/run/inspect/deliver` 全部可用。
- 两个示例 scenario 完成 validate → generate → build → run，并报告 `Executed`。
- 生成的 runner 只依赖 `duan` 和业务 package crate。
- 代码和当前文档中不再出现旧的 8 crate 公开拓扑或旧 CLI 命令。
- 可发布框架 package 的 `cargo package` 目标只有 `duan-macros`、`duan`、`duan-cli`。
- 干净克隆可以通过 workspace 和示例验证脚本。

## 取舍与非目标

- 一个公开 crate 意味着所有能力共享同一版本线。0.1 阶段接受这一取舍；如果未来发布节奏明显分化，再评估拆回内部 crate。
- `runtime` 始终编译，因此 `scenario`-only 配置仍包含 runtime 基础代码。这是为了避免空 crate 和额外 feature 组合。
- CLI 不自动生成 runner，保持动作可预测；以后如需一键运行，另行设计高层命令，不改变 `generate/build/run` 的语义。
- 不保留旧 CLI 别名，不为旧 crate 名提供转发包。
- 本文不授权 push、tag、发布或远端仓库切换。
