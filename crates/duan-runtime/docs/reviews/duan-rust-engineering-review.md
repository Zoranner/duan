# DUAN Rust 工程评审报告

## 评审范围

本次评审对象为 DUAN 仓库的 Rust 工程体系，重点覆盖 Cargo 命令入口、质量门禁、执行契约文档同步、仓库治理配置和可复现性风险。

本次不评价业务功能完整性，不判断仿真语义是否满足产品需求。评审结论只基于已确认的仓库事实、用户批准的评审计划和已执行命令结果；本次同步修正了执行契约相关代码注释，未调整运行时行为。

## 检查依据

- 通用工程评审基线：验证路径必须可信，命令无法完成时不得写成通过；仓库治理规则不能误忽略应提交文件；文档与代码约定应保持一致。
- Rust 工程专项基线：`cargo fmt`、`cargo clippy`、`cargo test`、`cargo doc` 等入口需要清晰可执行；clippy warning 和测试入口不可用应作为工程风险记录。
- 项目事实：DUAN 是 Rust crate，仓库包含 `Cargo.toml`、根 `Cargo.lock`、`src/`、`tests/`、`benches/`、`docs/duan-docs/architecture/execution-contract.md`、`.editorconfig` 和 `rustfmt.toml`。
- 已确认的单一真值：`docs/duan-docs/architecture/execution-contract.md` 记录执行契约和 9 个动作点。
- 已执行验证结果：本报告“验证记录”章节中的命令输出和退出码。

## 验证记录

| 命令 | 结果 | 说明 |
| --- | --- | --- |
| `git status --short --branch` | exit 0 | 输出为 `## master...origin/master`，当时工作树干净。 |
| `cargo fmt --all -- --check` | exit 0 | 无错误输出。 |
| `cargo clippy --all-targets --all-features -- -D warnings` | exit 0 | 输出包含 `Finished dev profile`，未发现 warning。 |
| `cargo test --all-targets --all-features` | exit 124 | 超时；命令已经完成编译并开始运行 bench target，`runtime_world_bench` 因 stdout 管道关闭 panic。该命令不得记为通过。 |
| `cargo test --lib --tests --all-features` | exit 0 | 41 个 unit、7 个 `benchmark_support`、6 个 `execution_contract` 全部通过。 |
| `cargo doc --all-features --no-deps` | exit 0 | 已生成 `target/doc/duan/index.html`。 |

当前验证结论是：格式检查、clippy、库与集成测试、文档生成均可通过；全量 `cargo test --all-targets --all-features` 不适合作为日常测试入口，因为它会运行 Criterion bench target 并可能长时间占用执行窗口。

## 问题清单

### 日常测试入口与 bench target 混在一起

定性：违反硬性工程基线。

证据：`cargo test --all-targets --all-features` 实际执行结果为 exit 124 timeout。该命令完成编译后开始运行 benches，`runtime_world_bench` 因 stdout 管道关闭 panic。与此同时，`cargo test --lib --tests --all-features` 可稳定通过，覆盖 41 个 unit、7 个 `benchmark_support`、6 个 `execution_contract`。

风险：如果把 `cargo test --all-targets --all-features` 写成日常测试命令，会把正常测试和 Criterion benchmark 混在一起。CI、评审和本地验证会出现长时间运行、超时或 stdout 管道关闭后的 panic，导致维护者无法区分真实测试失败、bench 超时和运行环境中断。

建议：将日常测试入口明确为 `cargo test --lib --tests --all-features`。Criterion bench 单独运行，例如按需要执行具体 bench target，而不是纳入日常测试门禁。全量 bench 应作为性能专项命令处理，单独设置超时时间、输出保存方式和回归判定标准。

### 执行契约文档与代码阶段注释存在漂移风险

定性：文档漂移风险。

证据：`docs/duan-docs/architecture/execution-contract.md` 是当前执行契约的单一真值，并写明 9 个动作点；`src/world/step.rs` 顶部和相关阶段注释仍存在 7 阶段表述或编号错位风险。

风险：执行顺序是 runtime 的核心契约。如果代码注释继续保留旧阶段数量或旧编号，后续维护者在调整生命周期、事件派发、snapshot 或 bench 解释时，可能依据过期注释理解实现，造成契约说明与实际行为继续分叉。

处置：本次已按 `docs/duan-docs/architecture/execution-contract.md` 修正 `src/world/step.rs` 顶部说明和阶段注释，并将 `src/diagnostics/mod.rs` 的 `FramePhase` 注释改为日志聚合口径。整改目标不是重写执行逻辑，而是消除注释中的旧阶段数量、编号错位和动作点引用漂移。

### `Cargo.lock` 忽略规则与仓库现状冲突

定性：仓库治理风险。

证据：根 `.gitignore` 包含 `Cargo.lock`，但仓库根目录实际已有 `Cargo.lock`。这说明忽略规则和当前版本库状态不一致。

风险：后续依赖变更时，维护者可能误以为根锁文件不应更新或不应提交；也可能在清理工作树时删除锁文件，影响可复现构建和依赖审计。对于 Rust 仓库，`Cargo.lock` 是否提交取决于项目定位，但同一仓库不能同时表达“忽略锁文件”和“已有根锁文件作为版本化资产”两种相反规则。

建议：在两种策略中明确选择一种。

- 如果 DUAN 定位为纯库发布 crate，可移除根 `Cargo.lock`，并保留 `.gitignore` 中的 `Cargo.lock`。
- 如果 DUAN 定位为可复现工程仓库、包含 benches 和工程级验证入口，则取消 `.gitignore` 中的 `Cargo.lock`，并继续提交根锁文件。

### 可选工程配置仍可补强

定性：可选优化建议。

证据：仓库已包含 `.editorconfig` 和 `rustfmt.toml`，但当前未看到 `.gitattributes`、`rust-toolchain.toml`、`clippy.toml`。

风险：这些文件缺失不构成当前硬问题，因为本次验证中 fmt、clippy、test 和 doc 的关键路径已有明确结果。但在多人协作、跨平台换行、Rust 工具链版本收敛和 clippy 策略固化方面，仍存在依赖个人环境约定的空间。

建议：按团队维护成本决定是否补充。

- `.gitattributes`：固定文本换行、二进制识别和导出规则。
- `rust-toolchain.toml`：固定 Rust channel 或版本，降低本地与 CI 工具链漂移。
- `clippy.toml`：仅在项目需要统一阈值或策略时添加，不建议为了存在而新增空配置。

## 整改建议

### 优先明确验证入口

将日常质量门禁拆成两类：正确性验证使用 `cargo fmt --all -- --check`、`cargo clippy --all-targets --all-features -- -D warnings`、`cargo test --lib --tests --all-features`、`cargo doc --all-features --no-deps`；性能验证使用单独的 `cargo bench` 或具体 bench target。文档和脚本中不要再把 `cargo test --all-targets --all-features` 作为默认全量测试入口。

### 同步执行契约注释

以 `docs/duan-docs/architecture/execution-contract.md` 为单一真值，保持 `src/world/step.rs` 顶部说明、各动作点注释和 `FramePhase` 日志口径同步。后续若调整 runtime 行为，应先更新执行契约与回归测试，避免只改实现或只改注释。

### 统一锁文件策略

短期内先做仓库定位判断：纯库发布还是可复现工程仓库。选定后一次性调整 `.gitignore` 与根 `Cargo.lock` 的关系，避免后续依赖升级时反复出现锁文件状态争议。

### 视需要补充治理配置

`.gitattributes`、`rust-toolchain.toml`、`clippy.toml` 可以作为后续工程补强项处理。它们不应阻断当前版本，但适合作为多人协作和自动化验证完善时的低风险补充。

## 结论

DUAN 当前 Rust 基础质量门禁总体可用：格式检查、clippy、库与集成测试、文档生成均已有通过记录。主要工程风险集中在验证入口定义不准确以及 `Cargo.lock` 仓库治理策略不一致；执行契约注释漂移已在本次按单一真值完成同步。

本次评审不建议把 `cargo test --all-targets --all-features` 作为通过项或日常入口。后续整改应优先收敛测试与 bench 的边界，再明确锁文件策略。可选配置补强可以后置处理。
