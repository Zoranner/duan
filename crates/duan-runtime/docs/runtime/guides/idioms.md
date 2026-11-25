# 惯用法

本文档收录当前 DUAN API 下推荐的标准写法。历史 `step_with`、字符串域名、`Entity::new(...)`、`DomainRules` 等旧模型不再作为当前指南。

## 组件按语义分层

组件不只是数据结构，还应声明它在执行契约里的语义位置：

```rust
#[derive(Clone, Debug, PartialEq)]
struct Health {
    value: f64,
}
duan_runtime::reality!(Health);

#[derive(Clone, Debug, PartialEq)]
struct DesiredSpeed {
    value: f64,
}
duan_runtime::intent!(DesiredSpeed);
```

- `Belief`：实体本地认知，只能由实体读写，不进入快照。
- `Intent`：实体表达意图，域在 `S1` 读取。
- `Reality`：域裁定事实，实体和域通过稳定快照读取。

## 用 Entity::bundle 定义初始状态

实体通过 `Entity` trait 定义初始组件和本地决策：

```rust
struct Ship;

impl Entity for Ship {
    fn bundle() -> impl ComponentBundle + Send + 'static {
        (
            Health { value: 100.0 },
            DesiredSpeed { value: 0.0 },
        )
    }

    fn tick(ctx: &mut EntityContext) {
        let desired = ctx
            .snapshot()
            .get::<Health>(ctx.id())
            .map(|health| if health.value > 50.0 { 10.0 } else { 4.0 })
            .unwrap_or(0.0);

        ctx.set(DesiredSpeed { value: desired });
    }
}
```

`tick()` 只负责实体本地认知和意图，不应承担领域裁决。

## 域读快照写事实

域读取 `Reads` 快照，写入 `Writes` 活跃存储：

```rust
struct MotionDomain;

impl Domain for MotionDomain {
    type Writes = duan_runtime::component_set!(Velocity);
    type Reads = duan_runtime::component_set!(DesiredSpeed);
    type After = duan_runtime::domain_set!();

    fn compute(&mut self, ctx: &mut DomainContext<Self>, _delta_time: f64) {
        let intents: Vec<_> = ctx
            .each::<DesiredSpeed>()
            .map(|(id, speed)| (id, speed.value))
            .collect();

        for (id, speed) in intents {
            if let Some(velocity) = ctx.get_mut::<Velocity>(id) {
                velocity.vx = speed;
            }
        }
    }
}
```

先收集快照值到局部变量，再写活跃存储，是最稳妥的借用模式。

## 热路径双组件写入

当域需要同时写两个 `Writes` 组件时，优先使用 `ctx.get_pair_mut::<A, B>(id)`，避免在同一实体上反复 `get_mut()`：

```rust
if let Some((pos, vel)) = ctx.get_pair_mut::<Position, Velocity>(id) {
    pos.x += vel.vx * delta_time;
    pos.y += vel.vy * delta_time;
}
```

如果后续还要写第三个组件，先限制双组件借用作用域：

```rust
let speed = {
    let Some((pos, vel)) = ctx.get_pair_mut::<Position, Velocity>(id) else {
        return;
    };
    pos.x += vel.vx * delta_time;
    pos.y += vel.vy * delta_time;
    (vel.vx * vel.vx + vel.vy * vel.vy).sqrt()
};

if let Some(seeker) = ctx.get_mut::<SeekerState>(id) {
    seeker.traveled += speed * delta_time;
}
```

## 用事件表达发生了什么

事件应自包含，方便日志、回放和测试：

```rust
struct FireEvent {
    shooter: EntityId,
    target: EntityId,
}

impl Event for FireEvent {
    fn event_name(&self) -> &'static str {
        "fire"
    }
}
```

域发出事件：

```rust
ctx.emit(FireEvent { shooter, target });
```

Reaction 响应事件：

```rust
struct SpawnMissile;

impl Reaction<FireEvent> for SpawnMissile {
    fn react(&mut self, event: &FireEvent, world: &mut World) {
        let missile = world.spawn::<Missile>();
        world.event_debug_for(missile, "combat", "missile spawned");
        let _ = event;
    }
}
```

在 `step` 内，`world.spawn::<Missile>()` 会预留 ID，并在 command commit point 落地。

## 用 install 函数组织模块

在 runtime crate 内手写装配较多时，可以用 `install()` 把一组域和事件处理器收拢成辅助函数，避免把所有注册堆在入口里：

```rust
pub fn install(builder: WorldBuilder) -> WorldBuilder {
    builder
        .domain(MotionDomain)
        .on::<FireEvent>(SpawnMissile)
}
```

入口组合模块：

```rust
let world = World::builder()
    .apply(motion::install)
    .apply(combat::install)
    .build();
```

这只是 runtime 手写装配的组织习惯，不等于 package authoring 的长期入口。平台 package item 应由 Rust 注解或宏收集，再交给平台层生成或汇总注册信息。

## 测试和基准入口

行为测试优先使用 `World::step`、`World::get`、`World::is_alive` 和 Observer 采集事件侧结果。

性能基准使用：

```powershell
cargo bench --bench world_step_bench -- --noplot
```
