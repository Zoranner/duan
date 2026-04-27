# DUAN Execution Contract Alignment Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

> **Status:** Canonical Phase 0/1 execution plan. This plan is the primary implementation path for the architecture spec's `First Slice` and supersedes `2026-04-24-duan-execution-contract-and-determinism.md` for execution-contract work.

**Goal:** 为 DUAN 建立统一的执行契约，实现单一生命周期提交路径，并用测试锁定新的 step / event / command 可见性语义。

**Architecture:** 本计划只实现架构优化 spec 的 `First Slice`。先写 canonical contract 文档并把旧文档链接收敛到新真值，再用一组面向行为的集成测试锁定目标语义，最后引入 `CommandBuffer` 最小骨架，把 `EntityContext`、`DomainContext`、Timer 和 Reaction 的生命周期副作用统一为显式命令，并在单一 commit point 落地。

**Tech Stack:** Rust 2021, cargo test, cargo fmt, cargo clippy, Markdown docs

---

## File Structure

### New Files

- `docs/duan-docs/architecture/execution-contract.md`
  - DUAN 执行契约真值文档，定义 step phases、snapshot 可见性、event / reaction / observer 语义、command commit point。
- `tests/execution_contract.rs`
  - 面向行为的集成测试，锁定 entity/domain/reaction/timer 的提交时机和可见性。
- `src/runtime/commands.rs`
  - 新的命令层，定义 `WorldCommand` 与 `CommandBuffer`。

### Modified Files

- `docs/duan-docs/index.md`
  - 增加 `execution-contract.md` 链接。
- `docs/duan-docs/architecture/overview.md`
  - 删除旧 `step_with` / 准入残留，改为引用 execution contract。
- `docs/duan-docs/architecture/simulation-loop.md`
  - 以 command commit 语义重写阶段说明。
- `src/runtime/mod.rs`
  - 导出 `commands` 模块。
- `src/world/mod.rs`
  - 增加 `command_buffer` 字段和提交入口，调整 `destroy` 等 API 为 enqueue 语义。
- `src/world/step.rs`
  - 移除两次 `flush_pending` 语义，改为单一 `commit_commands`。
- `src/entity/context.rs`
  - 将 `spawn` / `destroy` 改为写入 `CommandBuffer`。
- `src/domain/context.rs`
  - 将 `spawn` / `destroy` 改为写入 `CommandBuffer`。
- `src/event/mod.rs`
  - 更新 trait 文档，明确 Reaction 是命令生产者。
- `src/runtime/timers/mod.rs`
  - 将定时器触发结果桥接为命令，而不是直接改 world lifecycle。
- `src/lib.rs`
  - 补导出，调整文档示例措辞。

---

### Task 1: Write The Canonical Contract Document

**Files:**
- Create: `docs/duan-docs/architecture/execution-contract.md`
- Modify: `docs/duan-docs/index.md`
- Modify: `docs/duan-docs/architecture/overview.md`
- Modify: `docs/duan-docs/architecture/simulation-loop.md`

- [ ] **Step 1: Create the new execution contract document**

```md
# 执行契约

本文档是 DUAN 运行时语义的单一真值。若其他文档、注释或示例与本文冲突，以本文为准。

## 帧模型

一次 `World::step(delta_time)` 按以下顺序执行：

1. 推进时钟，得到本帧 `delta_time`
2. 构建 `S0`，供实体阶段读取
3. 执行所有活跃实体 tick
4. 构建 `S1`，供域阶段读取
5. 按 `After` 拓扑顺序执行各域
6. 收集定时器到期结果并转化为命令
7. 分发事件：先 Reaction，后 Observer
8. 统一提交命令缓冲
9. 清理已销毁实体

## 可见性

- 实体阶段读取 `S0`
- 域阶段读取 `S1`
- 域不读取其他域本帧刚写入的 `Reality`
- Reaction 不直接修改主世界，只生产命令

## 生命周期

- `spawn` / `destroy` / timer self-destruct 统一写入 `CommandBuffer`
- 只有命令提交点会改变实体生命周期与实体集合
```

- [ ] **Step 2: Link the new doc from the docs index**

在 `docs/duan-docs/index.md` 的架构章节中插入一行：

```md
- [执行契约](./architecture/execution-contract.md) — 运行时 phases、可见性和命令提交语义
```

- [ ] **Step 3: Replace outdated overview wording with contract references**

把 `docs/duan-docs/architecture/overview.md` 中关于旧 `step_with` 和准入残留的段落，改成下面这组表述：

```md
世界初始化分为两部分：

1. 注册域与事件处理器，并完成调度顺序分析
2. 加载场景，创建初始实体

运行时执行真值见《执行契约》。概览文档只描述组成和职责，不重复定义阶段可见性或生命周期时机。
```

- [ ] **Step 4: Rewrite the simulation loop summary to match the new contract**

把 `docs/duan-docs/architecture/simulation-loop.md` 顶部摘要替换为：

```md
每一帧按以下顺序运行：

1. 时钟推进
2. 实体阶段（读 `S0`）
3. 域阶段（读 `S1`）
4. 定时器桥接
5. 事件分发
6. 命令提交
7. 清理

注意：生命周期变化不会在实体阶段、域阶段或 Reaction 内立即落地，而是统一在命令提交点生效。
```

- [ ] **Step 5: Review the doc-only diff**

Run: `git diff -- docs/duan-docs/index.md docs/duan-docs/architecture/overview.md docs/duan-docs/architecture/simulation-loop.md docs/duan-docs/architecture/execution-contract.md`

Expected:
- 只看到 execution contract 文档和旧运行时表述的收敛
- 不再出现 `step_with`、字符串域标识、准入残留作为当前真值

- [ ] **Step 6: Commit**

```bash
git add docs/duan-docs/index.md docs/duan-docs/architecture/overview.md docs/duan-docs/architecture/simulation-loop.md docs/duan-docs/architecture/execution-contract.md
git commit -m "Add DUAN execution contract documentation" -m "- add a canonical runtime contract document for phases, snapshots, events, and command commit semantics\n- replace outdated overview and simulation loop wording that still described legacy runtime behavior\n- link the new execution contract from the DUAN docs index so later refactors have a single documentation truth"
```

### Task 2: Lock The Target Semantics With Failing Tests

**Files:**
- Create: `tests/execution_contract.rs`

- [ ] **Step 1: Write the failing integration tests**

```rust
use duan::prelude::*;
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug, PartialEq)]
struct IntentFlag(pub u32);
duan::intent!(IntentFlag);

#[derive(Clone, Debug, PartialEq)]
struct RealityFlag(pub u32);
duan::reality!(RealityFlag);

struct SpawnIntentEntity;
impl Entity for SpawnIntentEntity {
    fn tick(ctx: &mut EntityContext) {
        ctx.spawn::<SpawnedByEntity>();
    }
}

struct SpawnedByEntity;
impl Entity for SpawnedByEntity {
    fn bundle() -> impl ComponentBundle + Send + 'static {
        (IntentFlag(1),)
    }
}

struct ReadIntentDomain {
    seen: Arc<Mutex<Vec<u32>>>,
}

impl Domain for ReadIntentDomain {
    type Writes = duan::component_set!();
    type Reads = duan::component_set!(IntentFlag);
    type After = duan::domain_set!();

    fn compute(&mut self, ctx: &mut DomainContext<Self>, _delta_time: f64) {
        let seen: Vec<u32> = ctx.each::<IntentFlag>().map(|(_, v)| v.0).collect();
        self.seen.lock().unwrap().extend(seen);
    }
}

struct DestroyEvent {
    id: EntityId,
}

impl Event for DestroyEvent {
    fn event_name(&self) -> &'static str {
        "destroy-event"
    }
}

struct EmitDestroyEvent;
impl Domain for EmitDestroyEvent {
    type Writes = duan::component_set!();
    type Reads = duan::component_set!(RealityFlag);
    type After = duan::domain_set!();

    fn compute(&mut self, ctx: &mut DomainContext<Self>, _delta_time: f64) {
        for id in ctx.entities::<RealityFlag>() {
            ctx.emit(DestroyEvent { id });
        }
    }
}

struct DestroyInReaction;
impl Reaction<DestroyEvent> for DestroyInReaction {
    fn react(&mut self, event: &DestroyEvent, world: &mut World) {
        world.destroy(event.id);
    }
}

struct ObserveDestroyVisibility {
    states: Arc<Mutex<Vec<bool>>>,
}

impl Observer<DestroyEvent> for ObserveDestroyVisibility {
    fn observe(&mut self, event: &DestroyEvent, world: &World) {
        self.states.lock().unwrap().push(world.is_alive(event.id));
    }
}

struct RealityEntity;
impl Entity for RealityEntity {
    fn bundle() -> impl ComponentBundle + Send + 'static {
        (RealityFlag(7),)
    }
}

#[test]
fn entity_phase_spawn_is_visible_to_domain_in_same_step() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let mut world = World::builder()
        .domain(ReadIntentDomain {
            seen: Arc::clone(&seen),
        })
        .build();

    world.spawn::<SpawnIntentEntity>();
    world.step(0.1);

    assert_eq!(*seen.lock().unwrap(), vec![1]);
}

#[test]
fn reaction_destroy_is_not_visible_inside_the_same_event_dispatch() {
    let states = Arc::new(Mutex::new(Vec::new()));
    let mut world = World::builder()
        .domain(EmitDestroyEvent)
        .on::<DestroyEvent>(DestroyInReaction)
        .observe::<DestroyEvent>(ObserveDestroyVisibility {
            states: Arc::clone(&states),
        })
        .build();

    let id = world.spawn::<RealityEntity>();
    world.step(0.1);

    assert_eq!(*states.lock().unwrap(), vec![true]);
    assert!(!world.is_alive(id));
}
```

- [ ] **Step 2: Run the new test file and verify it fails**

Run: `cargo test --test execution_contract -- --nocapture`

Expected:
- 至少一个测试失败
- `reaction_destroy_is_not_visible_inside_the_same_event_dispatch` 应失败，因为当前实现会让 Observer 看到 `false`
- 失败原因应指向当前生命周期提交模型与目标 contract 不一致，而不是测试文件语法错误

- [ ] **Step 3: Tighten the tests to assert the exact contract wording**

在同一个 `tests/execution_contract.rs` 中追加一个定时器测试：

```rust
#[test]
fn timer_self_destruct_applies_through_the_same_commit_path() {
    let mut world = World::new();
    let id = world.spawn::<RealityEntity>();
    world.schedule_timer(id, Timer::self_destruct(world.time() + 0.1));

    world.step(0.1);

    assert!(!world.is_alive(id));
}
```

- [ ] **Step 4: Re-run the failing tests**

Run: `cargo test --test execution_contract -- --nocapture`

Expected:
- 依然失败
- 所有失败都集中在 contract 差异，不出现 borrow checker 或缺少导入之类的基础错误

- [ ] **Step 5: Commit**

```bash
git add tests/execution_contract.rs
git commit -m "Add execution contract regression tests" -m "- add integration tests that describe the target entity/domain/reaction/timer visibility contract\n- make the current lifecycle timing mismatch visible before runtime refactors begin\n- use the tests as the safety rail for the upcoming command buffer migration"
```

### Task 3: Introduce The Command Buffer Skeleton

**Files:**
- Create: `src/runtime/commands.rs`
- Modify: `src/runtime/mod.rs`
- Modify: `src/world/mod.rs`
- Modify: `src/lib.rs`

- [ ] **Step 1: Add the command types**

创建 `src/runtime/commands.rs`：

```rust
use crate::entity::id::EntityId;
use crate::entity::PendingSpawn;

#[derive(Default)]
pub struct CommandBuffer {
    commands: Vec<WorldCommand>,
}

pub enum WorldCommand {
    Spawn(PendingSpawn),
    Destroy(EntityId),
    MarkDestroyed(EntityId),
}

impl CommandBuffer {
    pub fn push(&mut self, command: WorldCommand) {
        self.commands.push(command);
    }

    pub fn drain(&mut self) -> Vec<WorldCommand> {
        std::mem::take(&mut self.commands)
    }

    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }
}
```

- [ ] **Step 2: Export the commands module**

更新 `src/runtime/mod.rs`：

```rust
pub mod commands;
pub mod scheduler;
pub mod timers;
```

并在 `src/lib.rs` 增加：

```rust
pub use runtime::commands::{CommandBuffer, WorldCommand};
```

- [ ] **Step 3: Add the command buffer to World**

在 `src/world/mod.rs` 的 `World` 结构中加入：

```rust
pub(crate) command_buffer: crate::runtime::commands::CommandBuffer,
```

并在 builder 构建时初始化：

```rust
command_buffer: crate::runtime::commands::CommandBuffer::default(),
```

- [ ] **Step 4: Add a single command commit entrypoint**

在 `src/world/mod.rs` 添加新方法：

```rust
pub(crate) fn commit_commands(&mut self) {
    let commands = self.command_buffer.drain();

    for command in commands {
        match command {
            crate::runtime::commands::WorldCommand::Spawn(pending) => {
                let id = self.allocator.allocate();
                (pending.apply_fn)(id, &mut self.storage);
                self.entities.insert(
                    id,
                    crate::entity::EntityRecord {
                        id,
                        lifecycle: crate::entity::Lifecycle::Active,
                        tick_fn: pending.tick_fn,
                    },
                );
            }
            crate::runtime::commands::WorldCommand::Destroy(id) => {
                if let Some(rec) = self.entities.get_mut(&id) {
                    rec.lifecycle = crate::entity::Lifecycle::Destroying;
                }
                self.storage.remove_entity(id);
                self.timer_manager.remove_entity(id);
                if let Some(rec) = self.entities.get_mut(&id) {
                    rec.lifecycle = crate::entity::Lifecycle::Destroyed;
                }
            }
            crate::runtime::commands::WorldCommand::MarkDestroyed(id) => {
                if let Some(rec) = self.entities.get_mut(&id) {
                    rec.lifecycle = crate::entity::Lifecycle::Destroyed;
                }
            }
        }
    }
}
```

- [ ] **Step 5: Verify the crate still type-checks before wiring callers**

Run: `cargo check --all-targets`

Expected:
- PASS
- 只引入新增命令层，不改变现有行为

- [ ] **Step 6: Commit**

```bash
git add src/runtime/commands.rs src/runtime/mod.rs src/world/mod.rs src/lib.rs
git commit -m "Add command buffer skeleton to the runtime" -m "- introduce the runtime command types that will unify lifecycle and deferred side effects\n- add a single command commit entrypoint on World without switching existing callers yet\n- export the new command layer so later refactors can migrate contexts and timers incrementally"
```

### Task 4: Migrate Contexts, Timers, And Step Execution To The Single Commit Point

**Files:**
- Modify: `src/entity/context.rs`
- Modify: `src/domain/context.rs`
- Modify: `src/world/mod.rs`
- Modify: `src/world/step.rs`
- Modify: `src/runtime/timers/mod.rs`

- [ ] **Step 1: Replace pending spawn/destroy references in EntityContext**

把 `src/entity/context.rs` 的字段：

```rust
pub(crate) pending_spawns: &'w mut Vec<PendingSpawn>,
pub(crate) pending_destroys: &'w mut Vec<EntityId>,
```

替换为：

```rust
pub(crate) commands: &'w mut crate::runtime::commands::CommandBuffer,
```

并把 `spawn` / `destroy` 改成：

```rust
pub fn spawn<E: Entity>(&mut self) -> EntityId {
    let bundle = E::bundle();
    self.commands.push(crate::runtime::commands::WorldCommand::Spawn(
        PendingSpawn::new::<E>(bundle),
    ));
    EntityId::placeholder()
}

pub fn destroy(&mut self, id: EntityId) {
    self.commands
        .push(crate::runtime::commands::WorldCommand::Destroy(id));
}
```

- [ ] **Step 2: Apply the same migration to DomainContext**

在 `src/domain/context.rs` 做对应替换：

```rust
pub(crate) commands: &'w mut crate::runtime::commands::CommandBuffer,
```

以及：

```rust
pub fn spawn<E: Entity>(&mut self) -> EntityId {
    let bundle = E::bundle();
    self.commands.push(crate::runtime::commands::WorldCommand::Spawn(
        PendingSpawn::new::<E>(bundle),
    ));
    EntityId::placeholder()
}

pub fn destroy(&mut self, id: EntityId) {
    self.commands
        .push(crate::runtime::commands::WorldCommand::Destroy(id));
}
```

- [ ] **Step 3: Remove the old flush_pending path from step execution**

在 `src/world/step.rs`：

- 删除 `pending_spawns` / `pending_destroys` 局部变量
- 构造 `EntityContext` 和 `DomainContext` 时传入 `&mut world.command_buffer`
- 删除两处 `world.flush_pending(...)`
- 在 `do_event_dispatch` 之后、`cleanup_destroyed()` 之前加入：

```rust
world.commit_commands();
```

- [ ] **Step 4: Bridge timers into commands instead of direct lifecycle mutation**

把 `src/world/mod.rs::handle_timer_events()` 中的逻辑改成：

```rust
for evt in fired {
    match evt.callback {
        TimerCallback::SelfDestruct => {
            self.command_buffer
                .push(crate::runtime::commands::WorldCommand::Destroy(evt.entity_id));
        }
    }
}
```

并删除旧的直接 `rec.lifecycle = Lifecycle::Destroyed` 分支。

- [ ] **Step 5: Make World::destroy enqueue instead of mutate immediately**

把 `src/world/mod.rs` 中的 `destroy` 改成：

```rust
pub fn destroy(&mut self, id: EntityId) {
    self.command_buffer
        .push(crate::runtime::commands::WorldCommand::Destroy(id));
}
```

并新增一个仅内部使用的即时 helper：

```rust
pub(crate) fn destroy_immediate(&mut self, id: EntityId) {
    if let Some(rec) = self.entities.get_mut(&id) {
        rec.lifecycle = Lifecycle::Destroying;
    } else {
        return;
    }
    self.storage.remove_entity(id);
    self.timer_manager.remove_entity(id);
    if let Some(rec) = self.entities.get_mut(&id) {
        rec.lifecycle = Lifecycle::Destroyed;
    }
}
```

然后在 `commit_commands()` 的 `Destroy(id)` 分支里调用 `self.destroy_immediate(id)`。

- [ ] **Step 6: Run the regression tests**

Run: `cargo test --test execution_contract -- --nocapture`

Expected:
- PASS
- `entity_phase_spawn_is_visible_to_domain_in_same_step` 通过
- `reaction_destroy_is_not_visible_inside_the_same_event_dispatch` 通过
- `timer_self_destruct_applies_through_the_same_commit_path` 通过

- [ ] **Step 7: Run the full verification suite**

Run: `cargo fmt --all`

Expected:
- PASS

Run: `cargo clippy --all-targets --all-features -- -D warnings`

Expected:
- PASS

Run: `cargo test`

Expected:
- PASS
- 若本地环境仍缺 Windows linker 库，记录失败原因，但不得跳过前两条格式化和静态检查

- [ ] **Step 8: Commit**

```bash
git add src/entity/context.rs src/domain/context.rs src/world/mod.rs src/world/step.rs src/runtime/timers/mod.rs
git commit -m "Unify lifecycle side effects behind command commits" -m "- migrate entity, domain, timer, and reaction lifecycle changes to the runtime command buffer\n- remove the old phase-local flush_pending behavior in favor of a single command commit point\n- make the execution contract tests pass against the new canonical lifecycle timing"
```

### Task 5: Align Runtime Docs And Public Comments With The New Behavior

**Files:**
- Modify: `src/entity/context.rs`
- Modify: `src/domain/context.rs`
- Modify: `src/event/mod.rs`
- Modify: `src/world/mod.rs`
- Modify: `src/lib.rs`

- [ ] **Step 1: Fix the stale "Phase 5 executes spawn/destroy" comments**

将 `src/entity/context.rs` 和 `src/domain/context.rs` 中类似：

```rust
/// 实际 spawn 在 Phase 5 执行。
/// 实际销毁在 Phase 5 执行。
```

统一改为：

```rust
/// 生命周期命令会在本帧的统一 command commit point 落地。
```

- [ ] **Step 2: Update the event module docs to describe Reaction as a command producer**

在 `src/event/mod.rs` 文档块中替换核心描述：

```rust
//! - [`Reaction<E>`](Reaction)：接收事件并生成跨边界副作用命令。
//! - [`Observer<E>`](Observer)：只读消费事件，用于统计、日志、测试采集。
```

- [ ] **Step 3: Update the crate-level quick-start wording**

在 `src/lib.rs` 的快速开始说明附近补一句：

```rust
//! 事件处理器在分发阶段运行；Reaction 产生的生命周期副作用会在统一 command commit point 落地。
```

- [ ] **Step 4: Verify the final doc diff**

Run: `git diff -- src/entity/context.rs src/domain/context.rs src/event/mod.rs src/world/mod.rs src/lib.rs`

Expected:
- 只看到运行时语义措辞与新实现对齐
- 不再出现 “Phase 5 执行 spawn/destroy” 的旧表述

- [ ] **Step 5: Commit**

```bash
git add src/entity/context.rs src/domain/context.rs src/event/mod.rs src/world/mod.rs src/lib.rs
git commit -m "Align DUAN runtime documentation with command commit semantics" -m "- update context, event, and crate-level comments to match the new execution contract\n- remove stale wording that described lifecycle changes as phase-local or immediate mutations\n- keep public-facing examples and comments consistent with the command-based runtime behavior"
```

## Self-Review

- Spec coverage:
  - `First Slice` 的三项内容都已覆盖：canonical contract 文档、执行语义测试、`CommandBuffer` 最小骨架与接线。
  - `Second Slice` 和 `Third Slice` 没有混入本计划，后续应单独写 plan。
- Placeholder scan:
  - 计划中不使用 `TBD`、`TODO`、`implement later` 等占位。
  - 每个代码步骤都给了明确代码块或明确替换目标。
- Type consistency:
  - 统一使用 `CommandBuffer`、`WorldCommand`、`commit_commands()`、`Destroy`、`MarkDestroyed` 这组命名。
  - Context 迁移和 world wiring 使用同一套 API，不混用旧 `pending_spawns` / `pending_destroys`。
