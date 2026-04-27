# DUAN Execution Contract And Determinism Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

> **Status:** Superseded by `2026-04-24-duan-execution-contract-alignment.md` for execution-contract work. Keep this file only as an intermediate draft/reference; do not use it as the primary implementation plan. The canonical planning chain is now: `spec -> 2026-04-24-duan-execution-contract-alignment.md -> 2026-04-24-duan-performance-restructuring.md`.

**Goal:** 收敛 DUAN 的单一执行契约，统一副作用提交路径，修复确定性与实体 ID 回收问题，为后续性能重构打下稳定基础。

**Architecture:** 本计划只覆盖 Phase 0-2。先把 `step()` 的语义真值和测试边界钉死，再引入最小 `CommandBuffer`，把 entity/domain/reaction/timer 的生命周期副作用统一到单一 commit point，最后补上稳定执行顺序与 allocator 回收。快照实现和事件总线减重故意延后到下一份性能计划，避免在漂移契约上继续优化。

**Tech Stack:** Rust 2021, crate 内部单元测试, `cargo fmt`, `cargo clippy`

---

## File Structure

### Existing Files To Modify

- `src/world/step.rs`
  - 收敛帧阶段语义，复用单一 entity/domain 可见性模型，引入统一命令提交点。
- `src/world/mod.rs`
  - 承载 `World` 的命令提交、销毁清理与回收接线；补充边界测试。
- `src/entity/context.rs`
  - 将 `spawn` / `destroy` 写入统一命令缓冲，而不是写入独立 pending vec。
- `src/domain/context.rs`
  - 将 `spawn` / `destroy` 写入统一命令缓冲；保留读写边界不变。
- `src/event/mod.rs`
  - 收敛 `Reaction` 的副作用入口，让 reaction 不再直接改主世界。
- `src/runtime/timers/mod.rs`
  - 保持 timer 数据结构不变，但让 timer 触发结果接入统一命令路径。
- `docs/duan-docs/architecture/simulation-loop.md`
  - 更新真实 step contract。
- `docs/duan-docs/concepts/component.md`
  - 对齐 `Intent` / `Reality` 的阶段可见性说明。
- `docs/duan-docs/concepts/event.md`
  - 删除 `step_with` 等旧语义，改为 reaction/observer + command commit。
- `docs/duan-docs/concepts/entity.md`
  - 对齐实体 ID 是否复用、实体阶段是否拥有稳定顺序等真值。

### New Files To Create

- `src/world/command.rs`
  - 定义 `WorldCommand`、`CommandBuffer` 与统一提交顺序。

### Files Intentionally Deferred

- `src/storage/mod.rs`
- `src/snapshot/mod.rs`
- `src/event/mod.rs` 中的事件节点表示

这些文件在本计划里只做最小接线，不做快照/事件性能重构。

---

### Task 1: Freeze The Canonical Step Contract

**Files:**
- Create: `src/world/command.rs`
- Modify: `docs/duan-docs/architecture/simulation-loop.md`
- Modify: `docs/duan-docs/concepts/component.md`
- Modify: `docs/duan-docs/concepts/event.md`
- Modify: `docs/duan-docs/concepts/entity.md`

- [ ] **Step 1: 写出 canonical contract 的骨架文档**

在 `docs/duan-docs/architecture/simulation-loop.md` 中新增或替换为以下核心段落，先把“谁在何时看见什么”写成唯一真值：

```md
## Canonical Step Contract

DUAN 当前采用分阶段稳定视图：

1. `Phase 1` 推进时钟，得到本帧 `delta_time`
2. `Phase 2` 实体阶段读取 `S0`，允许写 `Belief / Intent`，只记录命令与事件
3. `Phase 3` 域阶段读取 `S1`（实体阶段写入 `Belief` 之外的数据后形成的稳定视图），允许写 `Reality`，只记录命令与事件
4. `Phase 4` 定时器到期结果转为命令
5. `Phase 5` 事件分发，Reaction 只写命令缓冲，Observer 只读
6. `Phase 6` 统一提交 `spawn / destroy / timer side effects`
7. `Phase 7` 清理已销毁实体并回收 ID

硬约束：

- 实体本帧写入的 `Intent` 对同帧域阶段可见
- 域阶段不读取其他域本帧刚写入的 `Reality`
- 生命周期副作用只有一个 commit point
- 事件分发不得绕过命令提交路径
```

- [ ] **Step 2: 同步更新组件与事件文档**

把组件文档和事件文档改成与上面一致的说法，不再保留“域总是读上一帧快照”或 “`step_with` 闭包直接处理自定义事件” 这类旧模型。关键内容如下：

```md
| 术语 | 写入阶段 | 对域可见性 |
| --- | --- | --- |
| `Belief` | Entity Phase | 域不可见 |
| `Intent` | Entity Phase | 对同帧 Domain Phase 可见（经 `S1`） |
| `Reality` | Domain Phase | 仅在下一稳定视图中可见 |
```

```md
Reaction 负责把跨边界副作用写入命令缓冲；Observer 严格只读。
事件分发阶段不再允许通过 reaction 直接同步修改主世界。
```

- [ ] **Step 3: 对齐实体文档中的 ID 真值**

将 `docs/duan-docs/concepts/entity.md` 中关于实体 ID 的表述改为允许槽位复用、依赖 generation 防悬空引用：

```md
标识的 `local_index` 在实体销毁后可以被复用，但复用时 `generation` 会递增。
因此旧的 `EntityId` 不再有效，框架通过代际区分新旧实体。
```

- [ ] **Step 4: 新增命令缓冲类型骨架**

创建 `src/world/command.rs`，先只落最小类型，不接实现逻辑：

```rust
use crate::entity::id::EntityId;
use crate::entity::PendingSpawn;
use crate::runtime::timers::Timer;

#[derive(Debug)]
pub(crate) enum WorldCommand {
    Spawn(PendingSpawn),
    Destroy(EntityId),
    ScheduleTimer { entity_id: EntityId, timer: Timer },
    CancelTimer { entity_id: EntityId, timer_id: String },
}

#[derive(Default, Debug)]
pub(crate) struct CommandBuffer {
    commands: Vec<WorldCommand>,
}

impl CommandBuffer {
    pub(crate) fn push(&mut self, command: WorldCommand) {
        self.commands.push(command);
    }

    pub(crate) fn drain(&mut self) -> Vec<WorldCommand> {
        std::mem::take(&mut self.commands)
    }
}
```

- [ ] **Step 5: 运行文档与类型骨架的基础检查**

Run:

```powershell
cargo check --all-targets
```

Expected:

```text
Finished `dev` profile ... target(s) in ...
```

- [ ] **Step 6: Commit**

```bash
git add docs/duan-docs/architecture/simulation-loop.md docs/duan-docs/concepts/component.md docs/duan-docs/concepts/event.md docs/duan-docs/concepts/entity.md src/world/command.rs
git commit -m "docs: freeze duan execution contract"
```

---

### Task 2: Add Failing Contract And Determinism Tests

**Files:**
- Modify: `src/world/mod.rs`

- [ ] **Step 1: 写出“同帧 Intent 对域可见”的失败测试**

在 `src/world/mod.rs` 的 `#[cfg(test)] mod tests` 中添加以下测试与桩类型：

```rust
#[derive(Clone, Debug, PartialEq)]
struct IntentValue(u32);
crate::intent!(IntentValue);

#[derive(Clone, Debug, PartialEq)]
struct RealityValue(u32);
crate::reality!(RealityValue);

struct WriterEntity;
impl Entity for WriterEntity {
    fn bundle() -> impl ComponentBundle + Send + 'static {
        (IntentValue(0), RealityValue(0))
    }

    fn tick(ctx: &mut crate::EntityContext) {
        ctx.set(IntentValue(1));
    }
}

struct MirrorDomain;
impl crate::Domain for MirrorDomain {
    type Writes = crate::component_set!(RealityValue);
    type Reads = crate::component_set!(IntentValue);
    type After = crate::domain_set!();

    fn compute(
        &mut self,
        ctx: &mut crate::domain::context::DomainContext<Self>,
        _delta_time: f64,
    ) {
        let ids: Vec<_> = ctx.each::<IntentValue>().map(|(id, _)| id).collect();
        for id in ids {
            let value = ctx.get::<IntentValue>(id).map(|v| v.0).unwrap_or(0);
            if let Some(out) = ctx.get_mut::<RealityValue>(id) {
                out.0 = value;
            }
        }
    }
}

#[test]
fn test_domain_sees_same_frame_intent_from_entity_phase() {
    let mut world = World::builder().domain(MirrorDomain).build();
    let id = world.spawn::<WriterEntity>();

    world.step(0.016);

    assert_eq!(world.get::<RealityValue>(id), Some(&RealityValue(1)));
}
```

- [ ] **Step 2: 写出实体 tick 稳定顺序测试**

继续在同一个测试模块中增加：

```rust
#[derive(Clone, Debug, PartialEq)]
struct TickOrder(u32);
crate::reality!(TickOrder);

struct EmitsTickOrder;
impl Entity for EmitsTickOrder {
    fn bundle() -> impl ComponentBundle + Send + 'static {
        (TickOrder(0),)
    }

    fn tick(ctx: &mut crate::EntityContext) {
        let local = ctx.id().local_index();
        ctx.emit(TestEvent { value: local });
    }
}

#[test]
fn test_entity_tick_order_is_stable_by_entity_id() {
    let log = Arc::new(Mutex::new(Vec::<u32>::new()));

    struct PushReaction {
        log: Arc<Mutex<Vec<u32>>>,
    }
    impl crate::event::Reaction<TestEvent> for PushReaction {
        fn react(&mut self, ev: &TestEvent, _world: &World) {
            self.log.lock().unwrap().push(ev.value);
        }
    }

    let mut world = World::builder()
        .on::<TestEvent>(PushReaction { log: Arc::clone(&log) })
        .build();

    let _a = world.spawn::<EmitsTickOrder>();
    let _b = world.spawn::<EmitsTickOrder>();
    let _c = world.spawn::<EmitsTickOrder>();

    world.step(0.016);

    assert_eq!(*log.lock().unwrap(), vec![1, 2, 3]);
}
```

- [ ] **Step 3: 写出 allocator 回收失败测试**

继续追加：

```rust
#[test]
fn test_destroyed_entity_slot_is_reused_with_new_generation() {
    let mut world = World::new();
    let id1 = world.spawn::<Dummy>();

    world.destroy(id1);
    world.cleanup_destroyed();

    let id2 = world.spawn::<Dummy>();

    assert_eq!(id1.local_index(), id2.local_index());
    assert_ne!(id1.generation(), id2.generation());
}
```

- [ ] **Step 4: 运行这些测试，确认至少一条失败**

Run:

```powershell
cargo test test_domain_sees_same_frame_intent_from_entity_phase test_entity_tick_order_is_stable_by_entity_id test_destroyed_entity_slot_is_reused_with_new_generation -- --nocapture
```

Expected:

```text
at least one test failed
```

最初预期：

- 同帧 intent 测试当前应该通过
- 稳定 tick 顺序测试当前高概率失败或不稳定
- allocator 回收测试当前失败

- [ ] **Step 5: Commit**

```bash
git add src/world/mod.rs
git commit -m "test: lock duan step contract and determinism boundaries"
```

---

### Task 3: Unify Spawn And Destroy Through CommandBuffer

**Files:**
- Modify: `src/world/mod.rs`
- Modify: `src/world/step.rs`
- Modify: `src/entity/context.rs`
- Modify: `src/domain/context.rs`
- Modify: `src/world/command.rs`

- [ ] **Step 1: 将上下文里的 pending vec 合并成命令缓冲**

先改上下文结构，把 `pending_spawns` / `pending_destroys` 换成单一 `commands`：

```rust
use crate::world::command::{CommandBuffer, WorldCommand};

pub struct EntityContext<'w> {
    pub(crate) entity_id: EntityId,
    pub(crate) storage: &'w mut Storage,
    pub(crate) snapshot: &'w Snapshot,
    pub(crate) commands: &'w mut CommandBuffer,
    pub(crate) events: &'w mut EventBuffer,
    pub(crate) clock: &'w TimeClock,
    pub(crate) logger: &'w LoggerHandle,
    pub delta_time: f64,
}

pub fn spawn<E: Entity>(&mut self) -> EntityId {
    let bundle = E::bundle();
    self.commands.push(WorldCommand::Spawn(PendingSpawn::new::<E>(bundle)));
    EntityId::placeholder()
}

pub fn destroy(&mut self, id: EntityId) {
    self.commands.push(WorldCommand::Destroy(id));
}
```

`DomainContext` 做同样替换。

- [ ] **Step 2: 在 `World` 中实现统一 commit**

在 `src/world/mod.rs` 中新增：

```rust
use crate::world::command::{CommandBuffer, WorldCommand};

pub(crate) fn commit_commands(&mut self, mut commands: CommandBuffer) {
    for command in commands.drain() {
        match command {
            WorldCommand::Spawn(ps) => {
                let id = self.allocator.allocate();
                (ps.apply_fn)(id, &mut self.storage);
                self.entities.insert(
                    id,
                    EntityRecord {
                        id,
                        lifecycle: Lifecycle::Active,
                        tick_fn: ps.tick_fn,
                    },
                );
            }
            WorldCommand::Destroy(id) => self.destroy(id),
            WorldCommand::ScheduleTimer { entity_id, timer } => {
                self.timer_manager.schedule(entity_id, timer);
            }
            WorldCommand::CancelTimer { entity_id, timer_id } => {
                self.timer_manager.cancel(entity_id, &timer_id);
            }
        }
    }
}
```

- [ ] **Step 3: 让 `step.rs` 显式拥有两个阶段快照和一个最终提交点**

把 `do_entity_ticks` 和 `do_domain_compute` 的签名改成接收外部命令缓冲；在 `run()` 中按下列结构编排：

```rust
let s0 = Snapshot::build(&world.storage);
let mut commands = CommandBuffer::default();
do_entity_ticks(world, &s0, &mut commands, frame_delta_time);

let s1 = Snapshot::build(&world.storage);
do_domain_compute(world, &s1, &mut commands, frame_delta_time);

world.handle_timer_events(&mut commands);

let events = world.events.drain();
do_event_dispatch(world, events, &mut commands, frame_delta_time);

world.commit_commands(commands);
world.cleanup_destroyed();
```

注意这里刻意保留 `S0 -> entity -> S1 -> domain` 语义，不在这一步改成单快照模型。

- [ ] **Step 4: 运行 contract 测试确认语义保持一致**

Run:

```powershell
cargo test test_domain_sees_same_frame_intent_from_entity_phase -- --exact
```

Expected:

```text
test test_domain_sees_same_frame_intent_from_entity_phase ... ok
```

- [ ] **Step 5: 运行格式化和静态分析**

Run:

```powershell
cargo fmt --all
cargo clippy --all-targets --all-features -- -D warnings
```

Expected:

```text
Finished ...
```

- [ ] **Step 6: Commit**

```bash
git add src/world/command.rs src/world/mod.rs src/world/step.rs src/entity/context.rs src/domain/context.rs
git commit -m "refactor: unify world side effects through command buffer"
```

---

### Task 4: Route Reactions And Timers Through The Same Commit Path

**Files:**
- Modify: `src/event/mod.rs`
- Modify: `src/world/step.rs`
- Modify: `src/world/mod.rs`
- Modify: `src/runtime/timers/mod.rs`
- Modify: `src/world/mod.rs` (tests)

- [ ] **Step 1: 收窄 Reaction 的写世界能力**

把 reaction trait 改成只拿只读 world 和命令缓冲：

```rust
use crate::world::command::CommandBuffer;

pub trait Reaction<E: Event>: Send + Sync + 'static {
    fn react(&mut self, event: &E, world: &World, commands: &mut CommandBuffer);
}

pub(crate) trait AnyReaction: Send + Sync {
    fn react_dyn(
        &mut self,
        event: &(dyn Any + Send + Sync),
        world: &World,
        commands: &mut CommandBuffer,
    );
}
```

同步修改 wrapper 和 `do_event_dispatch()`：

```rust
if let Some(mut reactions) = world.reactions.remove(&arc_event.type_id) {
    for r in &mut reactions {
        r.react_dyn(arc_event.inner.as_ref(), world, commands);
    }
    world.reactions.insert(arc_event.type_id, reactions);
}
```

- [ ] **Step 2: 将 timer 结果转成命令而不是直接改生命周期**

修改 `handle_timer_events()`：

```rust
pub(crate) fn handle_timer_events(&mut self, commands: &mut CommandBuffer) {
    let time = self.clock.time;
    let fired = self.timer_manager.check(time);

    for evt in fired {
        match evt.callback {
            TimerCallback::SelfDestruct => {
                commands.push(WorldCommand::Destroy(evt.entity_id));
            }
        }
    }
}
```

- [ ] **Step 3: 增加 reaction 只写命令的回归测试**

在 `src/world/mod.rs` 中新增：

```rust
#[test]
fn test_reaction_destroy_commits_after_event_dispatch() {
    struct KillReaction;
    impl crate::event::Reaction<TestEvent> for KillReaction {
        fn react(
            &mut self,
            _ev: &TestEvent,
            world: &World,
            commands: &mut crate::world::command::CommandBuffer,
        ) {
            let id = world.iter_entities::<RealityValue>().next().unwrap();
            commands.push(crate::world::command::WorldCommand::Destroy(id));
        }
    }

    let mut world = World::builder()
        .domain(EmitDomain { emit_value: 1 })
        .on::<TestEvent>(KillReaction)
        .build();
}
```

此测试的断言应验证：reaction 不直接改 world，而是在 commit 后实体才消失。

- [ ] **Step 4: 运行事件与 timer 相关测试**

Run:

```powershell
cargo test test_reaction_receives_event test_multiple_handlers_same_event test_timer_manager -- --nocapture
```

Expected:

```text
all selected tests passed
```

- [ ] **Step 5: Commit**

```bash
git add src/event/mod.rs src/world/step.rs src/world/mod.rs src/runtime/timers/mod.rs
git commit -m "refactor: route reaction and timer side effects through commit path"
```

---

### Task 5: Harden Determinism And Recycle Entity IDs

**Files:**
- Modify: `src/world/step.rs`
- Modify: `src/world/mod.rs`
- Modify: `src/entity/id.rs`
- Modify: `docs/duan-docs/architecture/simulation-loop.md`

- [ ] **Step 1: 固定 entity tick 顺序**

在 `do_entity_ticks()` 中把活跃实体收集改成按 `EntityId` 排序：

```rust
let mut active: Vec<TickEntry> = world
    .entities
    .values()
    .filter(|r| r.lifecycle.is_active())
    .map(|r| (r.id, r.tick_fn))
    .collect();

active.sort_unstable_by_key(|(id, _)| *id);
```

这一步先用排序收敛语义，不在本计划里引入新的活跃实体主索引结构。

- [ ] **Step 2: 在 cleanup 中接通 allocator 回收**

修改 `cleanup_destroyed()`：

```rust
for id in destroyed {
    self.entities.remove(&id);
    self.storage.remove_entity(id);
    self.allocator.deallocate(id);
}
```

并补充一个保护断言，避免占位符 `EntityId::placeholder()` 被错误回收：

```rust
if id == EntityId::default() {
    continue;
}
```

- [ ] **Step 3: 跑确定性与回收测试**

Run:

```powershell
cargo test test_entity_tick_order_is_stable_by_entity_id test_destroyed_entity_slot_is_reused_with_new_generation -- --nocapture
```

Expected:

```text
both tests passed
```

- [ ] **Step 4: 更新仿真循环文档中的确定性部分**

把确定性段落改成与实现一致的明确表述：

```md
为保证确定性，DUAN 当前固定以下顺序：

- 实体阶段按 `EntityId` 升序执行
- 域阶段按 scheduler 拓扑顺序执行
- 同类型 reaction / observer 按注册顺序执行
- 命令按产生顺序提交
- 定时器按 `(trigger_at, entity_id, timer_id)` 顺序处理
```

- [ ] **Step 5: 运行完整仓库检查**

Run:

```powershell
cargo fmt --all
cargo clippy --all-targets --all-features -- -D warnings
cargo test
```

Expected:

```text
fmt/clippy clean; tests pass
```

如果当前机器仍缺 `kernel32.lib` 等系统库，先记录为环境阻塞，再至少运行：

```powershell
cargo check --all-targets
```

但不要把“完整验证已完成”写成已达成。

- [ ] **Step 6: Commit**

```bash
git add src/world/step.rs src/world/mod.rs src/entity/id.rs docs/duan-docs/architecture/simulation-loop.md
git commit -m "fix: make world stepping deterministic and recycle entity ids"
```

---

## Self-Review

### Spec Coverage

- Finding 1
  - 已覆盖：Task 1、Task 2、Task 3
- Finding 2
  - 已覆盖：Task 2、Task 5
- Finding 3
  - 已覆盖：Task 2、Task 5
- 文档真值收敛
  - 已覆盖：Task 1、Task 5
- 生命周期与副作用统一提交
  - 已覆盖：Task 3、Task 4

### Placeholder Scan

- 无 `TBD`
- 无 “write tests for the above”
- 每个代码步骤都给了明确代码片段
- 每个任务都给了明确命令

### Type Consistency

- 统一使用 `src/world/command.rs`
- 统一使用 `CommandBuffer`
- 统一使用 `WorldCommand::{Spawn, Destroy, ScheduleTimer, CancelTimer}`
- 本计划刻意保留 `S0 -> entity -> S1 -> domain` 模型，不混入单快照方案

---

## Handoff Note

本计划故意不包含 Phase 3 性能重构（快照表示、事件节点减重、多组件 query API）。这些工作依赖本计划先把执行契约与确定性固定下来，完成后再单独出第二份性能实施计划。
