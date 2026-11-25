# 实体

实体（Entity）是仿真对象的模板。用户通过实现 `Entity` trait 定义实体的初始组件，以及可选的每帧行为。

在 DUAN 中，实体不是规则裁定者。实体可以维护内部认知、表达意图，也可以读取阶段快照；事实结果由域裁定。

## 基本职责

实体主要承担三件事：

- 通过 `bundle()` 提供初始组件。
- 通过 `tick()` 在实体阶段表达意图或更新内部认知。
- 通过 `EntityId` 在世界中被引用和查询。

实体不声明“属于哪些域”，域也不维护实体归属列表。当前模型中，域通过组件快照和读写声明决定自己处理哪些实体。

## 定义实体

最小实体只需要实现 `bundle()`：

```rust
use duan_runtime::{ComponentBundle, Entity, World};

#[derive(Clone)]
struct Position {
    x: f64,
    y: f64,
}
duan_runtime::reality!(Position);

struct Ship;

impl Entity for Ship {
    fn bundle() -> impl ComponentBundle + Send + 'static {
        (Position { x: 0.0, y: 0.0 },)
    }
}
```

创建实体：

```rust
let mut world = World::new();
let ship = world.spawn::<Ship>();
```

## 实体阶段

实体可以实现 `tick()`。`tick()` 在每帧的实体阶段运行，读取 `S0` 快照，并可写入自身允许写入的组件。

常见用途：

- 根据内部认知生成意图。
- 更新只属于实体自己的内部状态。
- 发出事件或请求生命周期命令。

示例：

```rust
use duan_runtime::EntityContext;

#[derive(Clone)]
struct DesiredSpeed(f64);
duan_runtime::intent!(DesiredSpeed);

struct Vehicle;

impl Entity for Vehicle {
    fn bundle() -> impl ComponentBundle + Send + 'static {
        (DesiredSpeed(0.0),)
    }

    fn tick(ctx: &mut EntityContext) {
        ctx.set(DesiredSpeed(12.0));
    }
}
```

## 标识与生命周期

`World::spawn::<E>()` 返回 `EntityId`。实体销毁后，本地槽位可以复用，但 generation 会变化，旧 `EntityId` 不会误指向新实体。

生命周期变化通过命令缓冲统一提交。`spawn` / `destroy` 在当前阶段不会立刻改变所有可见性，具体时机以 [执行契约](../architecture/execution-contract.md) 为准。

## 与域的关系

域通过组件查询实体，而不是通过成员列表查询实体。比如运动域可以遍历所有拥有速度组件的实体，战斗域可以遍历所有拥有武器组件的实体。

实体和域之间的推荐分工：

- 实体表达“我想做什么”。
- 域裁定“世界事实是什么”。
- 事件描述“发生了什么”。

## 设计建议

- 把实体当成业务对象模板，不要把复杂裁定逻辑塞进 `tick()`。
- 将可被规则读取的输入建模为 `Intent`。
- 将世界事实建模为 `Reality`，并交给域写入。
- 将实体内部、不应被其他对象读取的信息建模为 `Belief`。
