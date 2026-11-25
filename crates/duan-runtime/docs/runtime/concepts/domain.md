# 域

域（Domain）是 DUAN 的权威计算单元。实体在 `tick()` 中表达意图，域在 `compute()` 中裁定事实。

运行时阶段与可见性以 [执行契约](../architecture/execution-contract.md) 为准。

## 核心职责

- 读取 `Reads` 中声明的 `Intent` / `Reality` 组件快照。
- 写入 `Writes` 中声明的 `Reality` 组件。
- 发出事件，交给 Reaction / Observer 在事件分发阶段处理。
- 发出生命周期命令，例如 `ctx.spawn::<E>()` 或 `ctx.destroy(id)`，命令在统一 command commit point 落地。

域不维护“实体归属列表”或准入钩子。当前模型中，域通过类型声明表达读写边界，运行时通过组件存储查询实际参与计算的实体。

## 定义域

域需要实现 `Domain` trait：

```rust
use duan_runtime::{Domain, DomainContext};

#[derive(Clone, Debug, PartialEq)]
struct Position {
    x: f64,
    y: f64,
}
duan_runtime::reality!(Position);

#[derive(Clone, Debug, PartialEq)]
struct Velocity {
    vx: f64,
    vy: f64,
}
duan_runtime::reality!(Velocity);

struct MotionDomain;

impl Domain for MotionDomain {
    type Writes = duan_runtime::component_set!(Position);
    type Reads = duan_runtime::component_set!(Velocity);
    type After = duan_runtime::domain_set!();

    fn compute(&mut self, ctx: &mut DomainContext<Self>, delta_time: f64) {
        let ids: Vec<_> = ctx.entities::<Velocity>().collect();

        for id in ids {
            let Some(vel) = ctx.get::<Velocity>(id) else {
                continue;
            };
            let (vx, vy) = (vel.vx, vel.vy);

            if let Some(pos) = ctx.get_mut::<Position>(id) {
                pos.x += vx * delta_time;
                pos.y += vy * delta_time;
            }
        }
    }
}
```

## 读写边界

`DomainContext<D>` 会校验组件是否出现在当前域的声明中：

| 操作 | 数据来源 | 要求 |
| --- | --- | --- |
| `ctx.get::<T>(id)` | `S1` 阶段快照 | `T` 在 `D::Reads` 中 |
| `ctx.each::<T>()` | `S1` 阶段快照 | `T` 在 `D::Reads` 中 |
| `ctx.entities::<T>()` | `S1` 阶段快照 | `T` 在 `D::Reads` 中 |
| `ctx.get_mut::<T>(id)` | 活跃存储 | `T` 在 `D::Writes` 中 |
| `ctx.each_mut::<T>()` | 活跃存储 | `T` 在 `D::Writes` 中 |
| `ctx.get_pair_mut::<A, B>(id)` | 活跃存储 | `A` 和 `B` 都在 `D::Writes` 中 |

未声明的读写会 panic，使错误尽早暴露。这个边界目前是运行时校验，不应文档化为编译期保证。

## 执行顺序

`type After = duan_runtime::domain_set!(...)` 声明当前域必须在其他域之后执行。`WorldBuilder::build()` 会构建调度顺序，并在发现循环依赖或写冲突时 panic。

```rust
struct CollisionDomain;

impl Domain for CollisionDomain {
    type Writes = duan_runtime::component_set!();
    type Reads = duan_runtime::component_set!(Position);
    type After = duan_runtime::domain_set!(MotionDomain);

    fn compute(&mut self, ctx: &mut DomainContext<Self>, _delta_time: f64) {
        for (_id, _pos) in ctx.each::<Position>() {
            // 读取 MotionDomain 之前帧阶段稳定下来的位置视图。
        }
    }
}
```

域阶段读取同一个 `S1`。因此一个域在本帧写入的 `Reality` 不会被另一个域通过 `ctx.get()` 或 `ctx.each()` 读到；这避免了“域间阶段内隐式提交”。

## 事件与生命周期

域可以通过 `ctx.emit(event)` 发出事件。事件在域阶段结束后分发：

```rust
use duan_runtime::{EntityId, Event};

struct HitEvent {
    target: EntityId,
}

impl Event for HitEvent {
    fn event_name(&self) -> &'static str {
        "hit"
    }
}
```

域也可以请求生命周期变化：

```rust
ctx.spawn::<MissileEntity>();
ctx.destroy(target_id);
```

这些调用只写入命令缓冲，不会立刻改变当前阶段的世界可见性。命令统一在 command commit point 生效。

## 装配

域通过 `WorldBuilder` 注册：

```rust
let mut world = World::builder()
    .domain(MotionDomain)
    .domain(CollisionDomain)
    .build();
```

大型项目推荐把一个子系统封装为 `install` 函数：

```rust
use duan_runtime::WorldBuilder;

pub fn install(builder: WorldBuilder) -> WorldBuilder {
    builder
        .domain(MotionDomain)
        .domain(CollisionDomain)
}
```

然后在入口统一装配：

```rust
let world = World::builder()
    .apply(physics::install)
    .build();
```

## 设计建议

- 让域只负责一个领域的权威计算。
- 通过 `Reads` / `Writes` 明确声明数据边界。
- 使用事件表达“发生了什么”，使用命令表达生命周期副作用。
- 热路径中需要同时写两个组件时，优先使用 `ctx.get_pair_mut::<A, B>(id)`。
- 需要跨帧缓存时，把状态放在域结构体字段中，并在实体销毁相关事件或命令语义下自行清理。
