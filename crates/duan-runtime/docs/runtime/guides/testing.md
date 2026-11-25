# 测试域逻辑

本文档描述如何用标准 `#[test]` 验证 DUAN 仿真逻辑。当前公开测试入口是 `World::step`、`World::get`、`World::is_alive`、Observer 采集和普通 Rust 断言。

## 最小测试结构

```rust
use duan_runtime::{ComponentBundle, Domain, DomainContext, Entity, EntityContext, World};

#[derive(Clone, Debug, PartialEq)]
struct IntentValue(u32);
duan_runtime::intent!(IntentValue);

#[derive(Clone, Debug, PartialEq)]
struct RealityValue(u32);
duan_runtime::reality!(RealityValue);

struct WriterEntity;

impl Entity for WriterEntity {
    fn bundle() -> impl ComponentBundle + Send + 'static {
        (IntentValue(0), RealityValue(0))
    }

    fn tick(ctx: &mut EntityContext) {
        ctx.set(IntentValue(1));
    }
}

struct MirrorDomain;

impl Domain for MirrorDomain {
    type Writes = duan_runtime::component_set!(RealityValue);
    type Reads = duan_runtime::component_set!(IntentValue);
    type After = duan_runtime::domain_set!();

    fn compute(&mut self, ctx: &mut DomainContext<Self>, _delta_time: f64) {
        let values: Vec<_> = ctx
            .each::<IntentValue>()
            .map(|(id, value)| (id, value.0))
            .collect();

        for (id, value) in values {
            if let Some(out) = ctx.get_mut::<RealityValue>(id) {
                out.0 = value;
            }
        }
    }
}

#[test]
fn domain_sees_same_frame_intent_from_entity_phase() {
    let mut world = World::builder().domain(MirrorDomain).build();
    let id = world.spawn::<WriterEntity>();

    world.step(0.1);

    assert_eq!(world.get::<RealityValue>(id), Some(&RealityValue(1)));
}
```

## 采集事件

事件不通过 `step_collect` 返回。需要断言事件时，注册一个测试 Observer，把结果写入 `Arc<Mutex<_>>`：

```rust
use std::sync::{Arc, Mutex};

use duan_runtime::{EntityId, Event, Observer, World};

struct HitEvent {
    target: EntityId,
}

impl Event for HitEvent {
    fn event_name(&self) -> &'static str {
        "hit"
    }
}

struct CollectHits {
    hits: Arc<Mutex<Vec<EntityId>>>,
}

impl Observer<HitEvent> for CollectHits {
    fn observe(&mut self, event: &HitEvent, _world: &World) {
        self.hits.lock().unwrap().push(event.target);
    }
}
```

测试中装配：

```rust
let hits = Arc::new(Mutex::new(Vec::new()));
let mut world = World::builder()
    .domain(CombatDomain)
    .observe::<HitEvent>(CollectHits {
        hits: Arc::clone(&hits),
    })
    .build();

world.step(0.1);

assert_eq!(hits.lock().unwrap().len(), 1);
```

## 断言生命周期

生命周期命令在 command commit point 生效。测试同帧事件分发可见性时，应分别断言 Observer 内看到的状态和 `step()` 返回后的状态。

```rust
let id = world.spawn::<TargetEntity>();
world.destroy(id);

assert!(!world.is_alive(id));
```

在 `step` 内由域、定时器或 Reaction 发出的销毁命令，会在本帧命令提交点落地；`world.step(dt)` 返回后可以用 `world.is_alive(id)` 断言最终状态。

## 可重复单步

固定 `delta_time` 可以让测试具有可重复性：

```rust
for _ in 0..60 {
    world.step(1.0 / 60.0);
}

assert!(world.time() > 0.9);
```

当前执行契约要求以下顺序稳定：

- 实体 tick 按 `EntityId` 顺序执行。
- 域按 `After` 拓扑顺序执行。
- 同类型 Reaction / Observer 按注册顺序执行。
- 命令按产生顺序提交。
- 定时器按 `(trigger_at, entity_id, timer_id)` 顺序触发。

这些边界可参考 `tests/execution_contract.rs`。

## 性能基准

执行：

```powershell
cargo bench --bench world_step_bench -- --noplot
```

重点观察：

- 空世界 `step` 的固定成本。
- `10k` 实体 `step` 的成本。
- dirty snapshot overlay 和事件分发是否退化。

如果当前机器缺少完整 Windows linker / SDK，至少先确认：

```powershell
cargo check --benches
```

## 最佳实践

- 每个测试聚焦一个行为。
- 使用最少实体、域和事件处理器复现目标语义。
- 优先断言公开 API：`World::get`、`World::is_alive`、`World::time`。
- 对事件结果使用 Observer 收集，不依赖不存在的事件返回 API。
- 对 lifecycle / timer / reaction 可见性，优先补集成测试而不是只看示例输出。
