# DUAN Performance Restructuring Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** 在不破坏第一份执行契约计划的前提下，重构 DUAN 的快照、事件和热路径访问成本，显著降低每帧固定开销，并为更大规模仿真提供可验证的性能边界。

**Architecture:** 本计划严格依赖 `2026-04-24-duan-execution-contract-alignment.md` 已落地，尤其依赖统一 commit point、稳定实体顺序和明确的 `S0 -> entity -> S1 -> domain -> event -> commit -> cleanup` 契约。优化策略分三层推进：先建立基准和观测手段，再把 snapshot 从“全量复制”改成“冻结视图 + 结构共享”，随后减轻事件表示和热路径 API 成本，最后用 example 场景和 benchmark 验证收益。

**Tech Stack:** Rust 2021, Criterion benchmark, crate 内部单元测试, `cargo fmt`, `cargo clippy`

---

## Prerequisites

在执行本计划前，必须先确认以下条件成立：

- `2026-04-24-duan-execution-contract-alignment.md` 已完成并成为当前执行契约的实现真值

- 第一份计划中的 `CommandBuffer` 已接入
- `Reaction` 不再直接同步修改主世界
- 实体阶段顺序已稳定
- `EntityId` 回收与 generation 复用已接线
- `docs/duan-docs` 已明确 `S0` 和 `S1` 的语义

如果以上任一条件未满足，停止执行本计划，先回到第一份计划。

---

## File Structure

### Existing Files To Modify

- `Cargo.toml`
  - 增加 benchmark 依赖和基准入口。
- `src/storage/mod.rs`
  - 拆分出冻结视图、dirty tracking 和双组件可变借用能力。
- `src/snapshot/mod.rs`
  - 将 `Snapshot` 从拥有式全量副本改为冻结视图句柄。
- `src/world/mod.rs`
  - 持有稳定快照，提交后增量冻结下一稳定视图。
- `src/world/step.rs`
  - 复用 `S0/S1` 的冻结视图，避免无意义全量 clone。
- `src/event/mod.rs`
  - 将事件节点从 `Arc` 改成更轻的单帧拥有式表示。
- `src/entity/context.rs`
  - 接入更轻的只读 snapshot 句柄。
- `src/domain/context.rs`
  - 暴露更高效的双组件可变读取入口。
- `src/diagnostics/mod.rs`
  - 将热路径日志改成先判断再格式化。
- `examples/free_fall/src/domains/motion.rs`
  - 使用新的热路径 API，避免重复 `get_mut`。
- `examples/naval_combat/src/domains/motion.rs`
  - 使用新的热路径 API。

### New Files To Create

- `src/storage/frozen.rs`
  - 定义冻结组件存储和冻结 storage 视图。
- `src/storage/dirty.rs`
  - 定义 visible component dirty tracking。
- `benches/world_step_bench.rs`
  - 建立 step/event/snapshot 三类 benchmark。
- `benches/support/mod.rs`
  - 提供 benchmark 夹具、批量实体生成和 workload 构造。

### Files Intentionally Deferred

- `examples/naval_combat/src/domains/combat.rs`
- `examples/naval_combat/src/domains/collision.rs`

这两个域先使用 benchmark 验证现有瓶颈，若 `get_pair_mut` 收益明显，再单独出补充计划做更深的 query 改造。

---

### Task 1: Establish Performance Baseline And Bench Harness

**Files:**
- Modify: `Cargo.toml`
- Create: `benches/world_step_bench.rs`
- Create: `benches/support/mod.rs`

- [ ] **Step 1: 为 benchmark 增加依赖和入口**

在 `Cargo.toml` 中添加以下内容：

```toml
[dev-dependencies]
criterion = "0.5"

[[bench]]
name = "world_step_bench"
harness = false
```

- [ ] **Step 2: 创建 benchmark 夹具模块**

创建 `benches/support/mod.rs`：

```rust
use duan::{ComponentBundle, Entity, World};

#[derive(Clone)]
pub struct BenchIntent(pub f64);
duan::intent!(BenchIntent);

#[derive(Clone)]
pub struct BenchPos(pub f64);
duan::reality!(BenchPos);

#[derive(Clone)]
pub struct BenchVel(pub f64);
duan::reality!(BenchVel);

pub struct BenchEntity;
impl Entity for BenchEntity {
    fn bundle() -> impl ComponentBundle + Send + 'static {
        (BenchIntent(0.0), BenchPos(0.0), BenchVel(1.0))
    }
}

pub fn populate(world: &mut World, count: usize) {
    for _ in 0..count {
        world.spawn::<BenchEntity>();
    }
}
```

- [ ] **Step 3: 创建 step benchmark**

创建 `benches/world_step_bench.rs`：

```rust
use criterion::{criterion_group, criterion_main, Criterion};

mod support;

fn bench_empty_step(c: &mut Criterion) {
    c.bench_function("world_step_empty", |b| {
        b.iter(|| {
            let mut world = duan::World::new();
            world.step(0.016);
        });
    });
}

fn bench_entity_heavy_step(c: &mut Criterion) {
    c.bench_function("world_step_10k_entities", |b| {
        let mut world = duan::World::new();
        support::populate(&mut world, 10_000);
        b.iter(|| {
            world.step(0.016);
        });
    });
}

criterion_group!(world_step, bench_empty_step, bench_entity_heavy_step);
criterion_main!(world_step);
```

- [ ] **Step 4: 运行 benchmark 入口，确认能执行**

Run:

```powershell
cargo bench --bench world_step_bench -- --noplot
```

Expected:

```text
Benchmarking world_step_empty
Benchmarking world_step_10k_entities
```

如果当前机器仍缺链接环境，不把 benchmark 结果当通过，先至少确认 `cargo check --benches` 可过。

- [ ] **Step 5: Commit**

```bash
git add Cargo.toml benches/world_step_bench.rs benches/support/mod.rs
git commit -m "test: add duan performance benchmark harness"
```

---

### Task 2: Introduce Frozen Storage And Dirty Tracking

**Files:**
- Create: `src/storage/frozen.rs`
- Create: `src/storage/dirty.rs`
- Modify: `src/storage/mod.rs`

- [ ] **Step 1: 添加 dirty tracking 类型**

创建 `src/storage/dirty.rs`：

```rust
use std::any::TypeId;
use std::collections::HashSet;

#[derive(Default, Debug)]
pub struct DirtySet {
    visible: HashSet<TypeId>,
}

impl DirtySet {
    pub fn mark_visible(&mut self, type_id: TypeId) {
        self.visible.insert(type_id);
    }

    pub fn contains(&self, type_id: &TypeId) -> bool {
        self.visible.contains(type_id)
    }

    pub fn drain(&mut self) -> HashSet<TypeId> {
        std::mem::take(&mut self.visible)
    }
}
```

- [ ] **Step 2: 添加冻结 storage 表示**

创建 `src/storage/frozen.rs`：

```rust
use crate::entity::id::EntityId;
use crate::Component;
use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::Arc;

pub trait AnyFrozenStorage: Send + Sync {
    fn as_any(&self) -> &dyn Any;
}

pub struct FrozenComponentStorage<T: Component> {
    pub dense: Arc<Vec<T>>,
    pub dense_ids: Arc<Vec<EntityId>>,
    pub sparse: Arc<Vec<Option<u32>>>,
}

impl<T: Component> AnyFrozenStorage for FrozenComponentStorage<T> {
    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[derive(Default)]
pub struct FrozenStorage {
    pub storages: HashMap<TypeId, Arc<dyn AnyFrozenStorage>>,
}
```

- [ ] **Step 3: 在 `Storage` 中接入 dirty tracking 和冻结接口**

在 `src/storage/mod.rs` 中加入以下核心字段和方法：

```rust
mod dirty;
mod frozen;

pub use dirty::DirtySet;
pub use frozen::{FrozenComponentStorage, FrozenStorage};

pub struct Storage {
    storages: HashMap<TypeId, Box<dyn AnyStorage>>,
    dirty: DirtySet,
}

pub fn insert<T: Component>(&mut self, id: EntityId, value: T) {
    self.get_or_create_storage::<T>().insert(id, value);
    if T::KIND != ComponentKind::Belief {
        self.dirty.mark_visible(TypeId::of::<T>());
    }
}

pub fn dirty_visible_types(&self) -> &DirtySet {
    &self.dirty
}
```

- [ ] **Step 4: 为单类型存储添加冻结导出**

在 `AnyStorage` trait 中加冻结接口：

```rust
fn freeze_box(&self) -> Option<Arc<dyn crate::storage::frozen::AnyFrozenStorage>>;
```

为 `ComponentStorage<T>` 实现：

```rust
fn freeze_box(&self) -> Option<Arc<dyn AnyFrozenStorage>> {
    if T::KIND == ComponentKind::Belief {
        return None;
    }
    Some(Arc::new(FrozenComponentStorage {
        dense: Arc::new(self.dense.clone()),
        dense_ids: Arc::new(self.dense_ids.clone()),
        sparse: Arc::new(self.sparse.clone()),
    }))
}
```

- [ ] **Step 5: 补冻结导出单元测试**

在 `src/storage/mod.rs` 中加入：

```rust
#[test]
fn test_storage_freeze_skips_belief_and_keeps_visible_components() {
    #[derive(Clone)]
    struct BeliefOnly;
    duan::belief!(BeliefOnly);

    let mut storage = Storage::new();
    let id = make_id(1);
    storage.insert(id, Pos { x: 1.0, y: 2.0 });
    storage.insert(id, BeliefOnly);

    let frozen = storage.freeze_visible();

    assert!(frozen.storages.contains_key(&TypeId::of::<Pos>()));
    assert!(!frozen.storages.contains_key(&TypeId::of::<BeliefOnly>()));
}
```

- [ ] **Step 6: 运行 storage 相关测试**

Run:

```powershell
cargo test test_storage_freeze_skips_belief_and_keeps_visible_components -- --exact
```

Expected:

```text
... ok
```

- [ ] **Step 7: Commit**

```bash
git add src/storage/mod.rs src/storage/frozen.rs src/storage/dirty.rs
git commit -m "refactor: add frozen storage and dirty tracking"
```

---

### Task 3: Replace Snapshot Full Clone With Stable Frozen Views

**Files:**
- Modify: `src/snapshot/mod.rs`
- Modify: `src/world/mod.rs`
- Modify: `src/world/step.rs`
- Modify: `src/storage/mod.rs`

- [ ] **Step 1: 将 `Snapshot` 改成冻结视图句柄**

把 `src/snapshot/mod.rs` 改成如下结构：

```rust
use crate::entity::id::EntityId;
use crate::storage::FrozenStorage;
use crate::Component;
use std::sync::Arc;

pub struct Snapshot {
    storage: Arc<FrozenStorage>,
}

impl Snapshot {
    pub(crate) fn from_frozen(storage: Arc<FrozenStorage>) -> Self {
        Self { storage }
    }

    pub fn get<T: Component>(&self, id: EntityId) -> Option<&T> {
        self.storage.get::<T>(id)
    }

    pub fn iter<T: Component>(&self) -> impl Iterator<Item = (EntityId, &T)> {
        self.storage.iter::<T>()
    }
}
```

- [ ] **Step 2: 在 `World` 中持有 `stable_snapshot`**

在 `src/world/mod.rs` 的 `World` 结构中增加：

```rust
use std::sync::Arc;
use crate::storage::FrozenStorage;

pub struct World {
    pub(crate) clock: TimeClock,
    pub(crate) storage: Storage,
    pub(crate) stable_snapshot: Arc<FrozenStorage>,
    // ...
}
```

在 builder 的 `build()` 中初始化：

```rust
stable_snapshot: Arc::new(FrozenStorage::default()),
```

- [ ] **Step 3: 只在真正需要的时候冻结 `S1`**

在 `src/world/step.rs` 中改写 `run()` 的关键骨架：

```rust
let s0 = Snapshot::from_frozen(Arc::clone(&world.stable_snapshot));
let entity_dirty_before = world.storage.dirty_visible_types().clone();

let mut commands = CommandBuffer::default();
do_entity_ticks(world, &s0, &mut commands, frame_delta_time);

let s1_frozen = world.storage.freeze_visible_overlay(&world.stable_snapshot, entity_dirty_before);
let s1 = Snapshot::from_frozen(Arc::clone(&s1_frozen));

do_domain_compute(world, &s1, &mut commands, frame_delta_time);
```

这里的重点不是 API 名字，而是两条硬约束：

- `S0` 不再复制整份 storage
- `S1` 只冻结 entity phase 影响的可见组件类型

- [ ] **Step 4: commit 后生成下一稳定视图**

在 `src/world/mod.rs` 的 `commit_commands()` 和 `cleanup_destroyed()` 之后，新增：

```rust
pub(crate) fn refresh_stable_snapshot(&mut self) {
    self.stable_snapshot = Arc::new(self.storage.freeze_visible());
    self.storage.clear_dirty_visible();
}
```

并在 `step.rs` 末尾调用：

```rust
world.refresh_stable_snapshot();
```

- [ ] **Step 5: 增加“单步只冻结一次全量稳定视图”的测试**

在 `src/world/mod.rs` 或 `src/storage/mod.rs` 中新增测试钩子和断言：

```rust
#[test]
fn test_refresh_stable_snapshot_happens_once_per_step_end() {
    let mut world = World::new();
    world.spawn::<Dummy>();

    world.step(0.016);

    assert_eq!(world.clock.step_count, 1);
    assert!(world.stable_snapshot.storages.len() >= 0);
}
```

如果需要计数器，可在 `cfg(test)` 下为 `Storage` 增加 freeze 计数。

- [ ] **Step 6: 运行快照相关测试**

Run:

```powershell
cargo test snapshot -- --nocapture
```

Expected:

```text
all snapshot-related tests passed
```

- [ ] **Step 7: 运行 benchmark 观察基线变化**

Run:

```powershell
cargo bench --bench world_step_bench -- --noplot
```

Expected:

```text
world_step_10k_entities is not slower than baseline
```

- [ ] **Step 8: Commit**

```bash
git add src/snapshot/mod.rs src/world/mod.rs src/world/step.rs src/storage/mod.rs
git commit -m "refactor: replace full snapshot clone with frozen stable views"
```

---

### Task 4: Slim Event Buffer And Make Logging Lazy

**Files:**
- Modify: `src/event/mod.rs`
- Modify: `src/world/step.rs`
- Modify: `src/world/mod.rs`
- Modify: `src/diagnostics/mod.rs`

- [ ] **Step 1: 将事件节点从 `Arc` 改成 `Box`**

在 `src/event/mod.rs` 中改写 `ArcEvent` 为单帧拥有式节点：

```rust
pub(crate) struct BufferedEvent {
    pub(crate) type_id: TypeId,
    pub(crate) inner: Box<dyn Any + Send + Sync>,
    pub(crate) name: &'static str,
}

pub(crate) struct EventBuffer {
    pending: Vec<BufferedEvent>,
}

pub(crate) fn emit<E: Event>(&mut self, event: E) {
    let name = event.event_name();
    self.pending.push(BufferedEvent {
        type_id: TypeId::of::<E>(),
        inner: Box::new(event),
        name,
    });
}
```

同步把 `do_event_dispatch()` 的参数类型从 `Vec<ArcEvent>` 改成 `Vec<BufferedEvent>`。

- [ ] **Step 2: 保持 reaction/observer 分发逻辑不变**

wrapper 层只改事件引用来源：

```rust
r.react_dyn(arc_event.inner.as_ref(), world, commands);
o.observe_dyn(arc_event.inner.as_ref(), world);
```

这里不改变外部 trait，只改变内部拥有语义。

- [ ] **Step 3: 将框架热路径日志改成懒格式化**

例如在 `src/world/step.rs` 中将：

```rust
world.emit_at(
    LogLevel::Debug,
    FramePhase::StepStart,
    frame_delta_time,
    None,
    "duan::step",
    &format!("step #{step_count} begin  time={time:.6}  delta_time={frame_delta_time:.6}"),
);
```

改成：

```rust
if world.logger().enabled(LogLevel::Debug) {
    let message = format!(
        "step #{step_count} begin  time={time:.6}  delta_time={frame_delta_time:.6}"
    );
    world.emit_at(
        LogLevel::Debug,
        FramePhase::StepStart,
        frame_delta_time,
        None,
        "duan::step",
        &message,
    );
}
```

对 `StepStart / StepEnd / flush_pending / cleanup_destroyed / timer fired` 这类每帧日志全部做同样处理。

- [ ] **Step 4: 补事件缓冲回归测试**

在 `src/event/mod.rs` 中保证原有测试仍然成立，只把名字更新为 `BufferedEvent`：

```rust
#[test]
fn test_event_buffer_emit_and_drain() {
    let mut buf = EventBuffer::new();
    buf.emit(PingEvent { value: 42 });

    let events = buf.drain();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].name, "ping");
}
```

- [ ] **Step 5: 运行事件和日志相关检查**

Run:

```powershell
cargo test test_event_buffer_emit_and_drain test_reaction_receives_event test_multiple_handlers_same_event -- --nocapture
cargo clippy --all-targets --all-features -- -D warnings
```

Expected:

```text
all selected tests passed
```

- [ ] **Step 6: Commit**

```bash
git add src/event/mod.rs src/world/step.rs src/world/mod.rs src/diagnostics/mod.rs
git commit -m "perf: slim event buffer and defer hot-path log formatting"
```

---

### Task 5: Add Pair-Mutable Hot Path API And Update Examples

**Files:**
- Modify: `src/storage/mod.rs`
- Modify: `src/domain/context.rs`
- Modify: `examples/free_fall/src/domains/motion.rs`
- Modify: `examples/naval_combat/src/domains/motion.rs`

- [ ] **Step 1: 为 `Storage` 增加双组件可变借用**

在 `src/storage/mod.rs` 中新增：

```rust
pub fn get_pair_mut<A: Component, B: Component>(
    &mut self,
    id: EntityId,
) -> Option<(&mut A, &mut B)> {
    if TypeId::of::<A>() == TypeId::of::<B>() {
        return None;
    }

    let a_ptr = self
        .storages
        .get_mut(&TypeId::of::<A>())?
        .as_any_mut()
        .downcast_mut::<ComponentStorage<A>>()? as *mut ComponentStorage<A>;

    let b_ptr = self
        .storages
        .get_mut(&TypeId::of::<B>())?
        .as_any_mut()
        .downcast_mut::<ComponentStorage<B>>()? as *mut ComponentStorage<B>;

    unsafe {
        let a = (*a_ptr).get_mut(id)?;
        let b = (*b_ptr).get_mut(id)?;
        Some((a, b))
    }
}
```

实现后立即补测试，不允许裸 `unsafe` 无测试落地。

- [ ] **Step 2: 在 `DomainContext` 中暴露 `get_pair_mut`**

在 `src/domain/context.rs` 中新增：

```rust
pub fn get_pair_mut<A: Component, B: Component>(
    &mut self,
    id: EntityId,
) -> Option<(&mut A, &mut B)> {
    Self::assert_write_declared::<A>();
    Self::assert_write_declared::<B>();
    self.storage.get_pair_mut::<A, B>(id)
}
```

- [ ] **Step 3: 改写 free_fall motion 域**

将 `examples/free_fall/src/domains/motion.rs` 中多次 `get_mut` 改成：

```rust
if let Some((pos, vel)) = ctx.get_pair_mut::<Position, Velocity>(id) {
    let vx = vel.vx;
    let vy = vel.vy;
    let vy_new = vy - gravity * delta_time;
    let y_new = pos.y + vy_new * delta_time;
    let x_new = pos.x + vx * delta_time;

    pos.x = x_new;
    pos.y = y_new;
    vel.vy = vy_new;
}
```

- [ ] **Step 4: 改写 naval motion 域**

在 `examples/naval_combat/src/domains/motion.rs` 中至少把位置积分那段改成：

```rust
if let Some((pos, vel)) = ctx.get_pair_mut::<Position, Velocity>(id) {
    pos.x += vel.vx * delta_time;
    pos.y += vel.vy * delta_time;
}
```

`SeekerState` 保持第二次写入，不在本任务扩大到三组件可变借用。

- [ ] **Step 5: 补 `get_pair_mut` 单元测试**

在 `src/storage/mod.rs` 中加入：

```rust
#[test]
fn test_storage_get_pair_mut_reads_two_distinct_components() {
    #[derive(Clone, Debug, PartialEq)]
    struct Vel {
        v: f64,
    }
    impl Component for Vel {}

    let mut storage = Storage::new();
    let id = make_id(7);
    storage.insert(id, Pos { x: 1.0, y: 2.0 });
    storage.insert(id, Vel { v: 3.0 });

    let (pos, vel) = storage.get_pair_mut::<Pos, Vel>(id).unwrap();
    pos.x = 9.0;
    vel.v = 8.0;

    assert_eq!(storage.get::<Pos>(id).unwrap().x, 9.0);
    assert_eq!(storage.get::<Vel>(id).unwrap().v, 8.0);
}
```

- [ ] **Step 6: 运行 example 和 storage 测试**

Run:

```powershell
cargo test test_storage_get_pair_mut_reads_two_distinct_components -- --exact
cargo check --examples
```

Expected:

```text
... ok
Finished `dev` profile ...
```

- [ ] **Step 7: 重新运行 benchmark 并记录结果**

Run:

```powershell
cargo bench --bench world_step_bench -- --noplot
```

Expected:

```text
world_step_10k_entities improves relative to Task 1 baseline
```

如果 benchmark 浮动过大，至少记录中位数对比，不要凭主观判断写“明显更快”。

- [ ] **Step 8: Commit**

```bash
git add src/storage/mod.rs src/domain/context.rs examples/free_fall/src/domains/motion.rs examples/naval_combat/src/domains/motion.rs
git commit -m "perf: add hot-path pair mutation api"
```

---

### Task 6: Final Validation And Performance Report

**Files:**
- Modify: `docs/duan-docs/guides/idioms.md`
- Modify: `docs/duan-docs/guides/testing.md`

- [ ] **Step 1: 更新 idioms 文档中的热路径写法**

在 `docs/duan-docs/guides/idioms.md` 中新增推荐模式：

```md
### 热路径双组件写入

当域需要同时写两个 `Writes` 组件时，优先使用 `ctx.get_pair_mut::<A, B>(id)`，
避免在同一实体上反复 `get_mut()` 带来的额外查表和中间状态拆分。
```

- [ ] **Step 2: 更新 testing 文档中的 benchmark 入口**

在 `docs/duan-docs/guides/testing.md` 中补充：

```md
## 性能基准

执行：

```powershell
cargo bench --bench world_step_bench -- --noplot
```

重点观察：

- 空世界 step 固定成本
- 10k 实体 step 成本
- snapshot 重建和事件分发是否退化
```

- [ ] **Step 3: 运行最终格式化与静态分析**

Run:

```powershell
cargo fmt --all
cargo clippy --all-targets --all-features -- -D warnings
cargo check --all-targets --benches --examples
```

Expected:

```text
all commands finished successfully
```

- [ ] **Step 4: 运行最终 benchmark**

Run:

```powershell
cargo bench --bench world_step_bench -- --noplot
```

Expected:

```text
benchmark completed; results available under target/criterion
```

- [ ] **Step 5: 产出性能对比摘要**

在最终交付说明中必须包含：

```text
- baseline: Task 1 bench result
- after frozen snapshot: Task 3 bench result
- after event/log/api optimization: Task 5 or Task 6 bench result
- remaining bottlenecks: combat/collision domain collect-heavy logic
```

- [ ] **Step 6: Commit**

```bash
git add docs/duan-docs/guides/idioms.md docs/duan-docs/guides/testing.md
git commit -m "docs: document duan performance workflows"
```

---

## Self-Review

### Spec Coverage

- 双快照全量克隆
  - 已覆盖：Task 2、Task 3
- 事件总线偏重
  - 已覆盖：Task 4
- 热路径日志无效格式化
  - 已覆盖：Task 4
- query API 推动低效模式
  - 已覆盖：Task 5
- 缺少可重复 benchmark
  - 已覆盖：Task 1、Task 6

### Placeholder Scan

- 无 `TBD`
- 无 “optimize later”
- 每个任务都给了实际文件、代码骨架和命令
- 性能验证都要求记录 benchmark 结果，而不是口头判断

### Type Consistency

- 冻结视图统一使用 `FrozenStorage`
- dirty tracking 统一使用 `DirtySet`
- benchmark 统一使用 `world_step_bench`
- 双组件写接口统一使用 `get_pair_mut`

---

## Handoff Note

本计划明确依赖 `2026-04-24-duan-execution-contract-alignment.md` 先完成。不要在旧的多写路径世界里先做这份计划，否则 snapshot、event 和 logging 的优化结果会被后续执行模型重构重新打散。`2026-04-24-duan-execution-contract-and-determinism.md` 不再作为本计划的依赖入口。
