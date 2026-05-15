# 执行契约

本文档是 DUAN 运行时语义的单一真值。若其他文档、注释或示例与本文冲突，以本文为准。

## 帧模型

一次 `World::step(delta_time)` 按以下顺序执行：

1. 推进时钟，得到本帧 `delta_time`
2. 构建 `S0`，供实体阶段读取
3. 执行所有活跃实体 tick
4. 基于实体阶段结束后的稳定组件视图构建 `S1`
5. 按 `After` 拓扑顺序执行各域
6. 收集定时器到期结果并转化为生命周期命令
7. 分发事件：先 Reaction，后 Observer
8. 统一提交命令缓冲
9. 清理已销毁实体

## 快照与可见性

### 实体阶段

- 实体阶段读取 `S0`
- 实体可直接写入自身的 `Belief` 与 `Intent`
- `Belief` 不进入快照，因此不会对域阶段可见
- 实体阶段对 `Intent` 的写入会进入 `S1`，因此对同帧域阶段可见

### 域阶段

- 域阶段读取 `S1`
- 域可直接写入 `Reality`
- 域不会读取其他域在本帧刚写入的 `Reality`，因为所有域都读取同一个 `S1`

### 生命周期与事件阶段

- `spawn` / `destroy` / timer `SelfDestruct` 统一写入 `CommandBuffer`
- 生命周期变化只会在命令提交点改变实体集合与实体存活状态
- Reaction 可以发出生命周期命令，但不会在当前事件分发过程中立即改变主世界可见性
- Observer 观察到的是同一轮事件分发中的提交前世界

## 生命周期提交规则

- `World::spawn*` 在帧外调用时立即落地；在 `step` 内调用时会预留 `EntityId` 并写入 `CommandBuffer`
- `EntityContext::spawn/destroy`
- `DomainContext::spawn/destroy`
- timer `SelfDestruct`
- `Reaction` 内部触发的 `world.spawn* / world.destroy(...)`

以上运行时内副作用统一进入 `CommandBuffer`，并只在本帧的 command commit point 落地。

## 确定性要求

以下顺序必须稳定：

- 活跃实体 tick 顺序
- 域执行顺序
- 同类型事件处理器顺序
- 命令提交顺序
- 定时器到期处理顺序

相同初始状态、相同输入和相同随机种子，应得到相同执行轨迹。
