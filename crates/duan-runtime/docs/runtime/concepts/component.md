# 组件

组件（Component）是附着在实体上的数据单元。DUAN 用组件表达对象的状态、意图、事实和内部认知。

组件只保存数据，不负责裁定规则。规则由域读取组件快照并写入自己负责的事实组件。

## 三类语义

DUAN 将组件分为三类：

| 语义 | Rust trait | 主要用途 | 快照可见性 |
| --- | --- | --- | --- |
| 认知 | `Belief` | 实体内部认知或私有状态 | 不进入快照 |
| 意图 | `Intent` | 实体向世界表达的请求、目标或输入 | 进入快照，只读 |
| 事实 | `Reality` | 当前客观成立的世界状态 | 进入快照，只读 |

定义组件时使用对应宏：

```rust
#[derive(Clone)]
struct Position {
    x: f64,
    y: f64,
}
duan_runtime::reality!(Position);

#[derive(Clone)]
struct MoveIntent {
    target_x: f64,
    target_y: f64,
}
duan_runtime::intent!(MoveIntent);

#[derive(Clone)]
struct LocalPlan {
    score: f64,
}
duan_runtime::belief!(LocalPlan);
```

## 组件与域

域通过 `Reads` 和 `Writes` 声明组件边界：

```rust
impl Domain for MotionDomain {
    type Reads = duan_runtime::component_set!(MoveIntent, Position);
    type Writes = duan_runtime::component_set!(Position);
    type After = duan_runtime::domain_set!();

    fn compute(&mut self, ctx: &mut DomainContext<Self>, delta_time: f64) {
        // ...
    }
}
```

读取来自阶段快照，写入进入当前帧活跃存储。未声明的读写会 panic，以便尽早暴露建模错误。

域不通过“准入规则”接纳实体。实体是否参与某个域的计算，取决于该域在计算中查询哪些组件，以及实体是否拥有这些组件。

## 设计原则

- 每个组件描述实体的一个清晰方面。
- 热路径中总是一起读取的数据，可以放在同一个组件里。
- 变化频率完全不同的数据，优先拆成不同组件。
- 可从其他组件稳定推导出的数据，不要重复存储。
- 不要在组件里放业务裁定逻辑。

## 常见组件

| 组件类型 | 适合语义 | 说明 |
| --- | --- | --- |
| 位置、速度、生命值 | `Reality` | 世界当前事实，通常由域写入 |
| 移动目标、开火请求、任务选择 | `Intent` | 实体或外部输入表达的请求 |
| 本地计划、内部记忆、私有估计 | `Belief` | 不希望进入公共快照的数据 |
| 雷达参数、武器参数 | 通常为 `Reality` 或 `Belief` | 取决于是否需要被域公开读取 |

## 存储与查询

组件按类型存储。用户通常不直接操作底层存储，而是通过 `World`、`EntityContext` 和 `DomainContext` 访问：

- `world.get::<T>(id)`：从世界读取组件。
- `ctx.get::<T>(id)` / `ctx.each::<T>()`：域从快照读取。
- `ctx.get_mut::<T>(id)` / `ctx.each_mut::<T>()`：域写入自己声明负责的组件。
- `ctx.set(value)`：实体阶段写入自身可写组件。
