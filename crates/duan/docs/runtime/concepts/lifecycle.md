# 生命周期

生命周期描述实体从生成到销毁和清理的过程。DUAN 将生命周期副作用集中到命令缓冲，并在固定提交点落地，避免同一阶段内出现半提交状态。

## 状态

### 活跃（Active）

实体已存在于世界中，可以被实体阶段和域阶段处理。常规 `World::spawn::<E>()` 会直接生成可用实体。

### 销毁中（Destroying）

实体已收到销毁请求，等待统一提交和清理。销毁命令不会在请求发生的瞬间改变当前阶段所有可见性。

### 已销毁（Destroyed）

实体已经从活跃集合中移除，并等待存储清理或槽位复用。

当前公开 API 更关注 `is_alive(id)`、`spawn`、`destroy` 和阶段可见性，不要求用户直接驱动这些内部状态。

## 命令提交

生命周期变化通过命令缓冲提交：

```rust
ctx.spawn::<Missile>();
ctx.destroy(target_id);
```

或在事件反应器中：

```rust
impl Reaction<HitEvent> for DestroyOnHit {
    fn react(&mut self, event: &HitEvent, world: &mut World) {
        world.destroy(event.target);
    }
}
```

这个 `Reaction` 示例属于 runtime `WorldBuilder` 的手写装配边界，不是平台 package authoring 的集中注册推荐写法。

这些命令在 command commit point 统一落地。事件处理阶段内的观察器不会因为前一个反应器刚请求销毁而立刻看到实体消失。

## 标识复用

实体销毁并清理后，本地槽位可以复用。`EntityId` 携带 generation，用于拒绝旧标识误访问新实体。

这意味着：

- 可以复用存储空间，降低长期运行成本。
- 旧 `EntityId` 不应被当作永久业务主键。
- 需要业务级稳定标识时，应在组件中单独建模。

## 与快照的关系

生命周期命令不会修改已经冻结的阶段快照。实体阶段读取 `S0`，域阶段读取 `S1`；命令提交后刷新稳定快照，下一帧才能按新状态读取。

详细时机见 [执行契约](../architecture/execution-contract.md)。

## 建模建议

- 不要在同一事件分发阶段依赖“刚销毁就立刻不可见”。
- 大量对象频繁生成和销毁是当前主要性能压力点，能复用业务状态时优先复用。
- 需要保留销毁原因、销毁时间或业务审计信息时，用事件或组件显式记录。
