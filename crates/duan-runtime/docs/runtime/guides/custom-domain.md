# 自定义域

本文档说明如何按当前 DUAN API 编写自定义域。运行时语义以 [执行契约](../architecture/execution-contract.md) 为准。

## 明确职责

先确定域的权威边界：

- 这个域裁定哪类事实？
- 需要读取哪些 `Intent` / `Reality`？
- 会写入哪些 `Reality`？
- 是否需要发出事件或生命周期命令？
- 是否依赖其他域先执行？

例如运动域通常读取转向意图和速度事实，写入位置与速度事实；碰撞域通常读取位置事实，发出碰撞事件或销毁命令。

## 定义组件语义

组件应先按语义分层：

```rust
use duan_runtime::{Domain, DomainContext};

#[derive(Clone, Debug, PartialEq)]
struct DesiredHeading {
    radians: f64,
}
duan_runtime::intent!(DesiredHeading);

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
```

`Belief` 只属于实体本地认知，不进入快照；`Intent` 由实体写入，域在 `S1` 读取；`Reality` 由域写入，其他阶段通过稳定快照读取。

## 实现 Domain

```rust
struct MotionDomain;

impl Domain for MotionDomain {
    type Writes = duan_runtime::component_set!(Position, Velocity);
    type Reads = duan_runtime::component_set!(DesiredHeading);
    type After = duan_runtime::domain_set!();

    fn compute(&mut self, ctx: &mut DomainContext<Self>, delta_time: f64) {
        let headings: Vec<_> = ctx
            .each::<DesiredHeading>()
            .map(|(id, heading)| (id, heading.radians))
            .collect();

        for (id, desired) in headings {
            let Some((pos, vel)) = ctx.get_pair_mut::<Position, Velocity>(id) else {
                continue;
            };

            let speed = (vel.vx * vel.vx + vel.vy * vel.vy).sqrt();
            vel.vx = desired.cos() * speed;
            vel.vy = desired.sin() * speed;
            pos.x += vel.vx * delta_time;
            pos.y += vel.vy * delta_time;
        }
    }
}
```

注意两点：

- `ctx.each::<T>()` 读取的是阶段快照，不能反映本帧其他域刚写入的 `Reality`。
- `ctx.get_mut::<T>()` / `ctx.get_pair_mut::<A, B>()` 写入活跃存储，类型必须出现在 `Writes` 中。

## 发出事件

事件用于表达计算结果，而不是隐藏状态修改：

```rust
use duan_runtime::{EntityId, Event};

struct OutOfBoundsEvent {
    entity: EntityId,
}

impl Event for OutOfBoundsEvent {
    fn event_name(&self) -> &'static str {
        "out-of-bounds"
    }
}

struct BoundaryDomain;

impl Domain for BoundaryDomain {
    type Writes = duan_runtime::component_set!();
    type Reads = duan_runtime::component_set!(Position);
    type After = duan_runtime::domain_set!(MotionDomain);

    fn compute(&mut self, ctx: &mut DomainContext<Self>, _delta_time: f64) {
        let ids: Vec<_> = ctx
            .each::<Position>()
            .filter_map(|(id, pos)| (pos.y < 0.0).then_some(id))
            .collect();

        for entity in ids {
            ctx.emit(OutOfBoundsEvent { entity });
            ctx.destroy(entity);
        }
    }
}
```

`ctx.destroy(entity)` 只写入命令缓冲。实体会在本帧 command commit point 后销毁。

## 注册 Reaction 和 Observer

Reaction 用于响应事件并产生副作用；Observer 用于只读记录、统计和测试采集。

```rust
use duan_runtime::{Observer, World};

struct LogOutOfBounds;

impl Observer<OutOfBoundsEvent> for LogOutOfBounds {
    fn observe(&mut self, event: &OutOfBoundsEvent, world: &World) {
        world.event_info_for(event.entity, "example", "entity left bounds");
    }
}

let world = World::builder()
    .domain(MotionDomain)
    .domain(BoundaryDomain)
    .observe::<OutOfBoundsEvent>(LogOutOfBounds)
    .build();
```

在 `step` 内，Reaction 中调用 `world.spawn*()` / `world.destroy(...)` 也会进入统一命令提交路径，不会立刻改变同一轮事件分发中 Observer 看到的存活状态。

## 组织大型域

推荐每个子系统暴露一个 `install` 函数：

```rust
use duan_runtime::WorldBuilder;

pub fn install(builder: WorldBuilder) -> WorldBuilder {
    builder
        .domain(MotionDomain)
        .domain(BoundaryDomain)
        .observe::<OutOfBoundsEvent>(LogOutOfBounds)
}
```

入口只负责组合：

```rust
let world = World::builder()
    .apply(motion::install)
    .apply(boundary::install)
    .build();
```

## 常见问题

### 域可以没有写入吗

可以。统计域、检测域或纯事件域可以只声明 `Reads`，把结果通过事件输出。

### 域可以动态创建实体吗

可以使用 `ctx.spawn::<E>()`。在域阶段调用时，新实体不会立刻进入当前域阶段快照，而是在 command commit point 落地，下一帧开始参与实体和域阶段。

### 域如何避免重复查表

需要同时写两个组件时使用 `ctx.get_pair_mut::<A, B>(id)`。需要先读后写时，把快照读到的值复制到局部变量，再进入写入逻辑。

### 域是否可以调用其他域服务

当前公开 API 以组件快照和 `After` 调度为主，没有稳定的跨域服务查询接口。需要同帧协作时，优先把上游结果建模为组件或事件，并用 `After` 明确执行顺序。
