# DUAN Architecture Optimization Design

## Context

DUAN 目前已经具备清晰的概念骨架：`Belief / Intent / Reality` 三元语义、`Entity` 与 `Domain` 分层、事件分发、快照读取、域依赖调度。这些抽象足以支撑示例场景，也已经能表达“实体表达意图，域裁定事实”的核心思想。

但在真实执行模型上，当前实现仍存在三个阻碍后续演进的核心问题：

- 语义契约没有收敛成单一真值。生命周期、事件副作用、定时器和阶段提交时机并不统一。
- 性能边界已经暴露。双快照全量克隆、事件总线分配成本、域内 `collect -> get_mut` 模式都会在规模上升后快速放大。
- 工程一致性不足。文档、注释和真实实现存在漂移，外部使用者难以判断哪些行为是保证，哪些只是当前实现副作用。

本设计的目标不是“修几个热点”，而是先确立一个可长期演进的 canonical contract，再按阶段完成执行模型、确定性、性能和文档的一体化收敛。

## Goal

建立 DUAN 的单一架构真值，并围绕该真值分阶段优化框架，使其同时满足以下目标：

- 执行语义可推导、可测试、可文档化。
- 生命周期与跨边界副作用拥有统一提交模型。
- 运行顺序和事件顺序具备可复现的确定性。
- 为后续性能优化预留清晰边界，而不是在漂移语义上做局部补丁。

## Non-Goals

- 本轮不直接引入并行域执行。
- 本轮不扩展新的仿真领域概念。
- 本轮不为了短期性能收益而破坏 `Belief / Intent / Reality` 的语义边界。
- 本轮不追求一次性完成所有重构；必须采用阶段化、可验证推进。

## Canonical Contract

### World Step Model

后续所有优化以统一的 step contract 为准。建议的目标模型如下：

- `Phase 1`：推进时钟，得到本帧 `delta_time`。
- `Phase 2`：实体阶段读取 `S0`（上一稳定世界视图），允许写 `Belief / Intent`，允许发出事件与命令，但不直接落地生命周期变化。
- `Phase 3`：基于实体阶段提交后的稳定视图构建 `S1`，域阶段只读 `S1`，写 `Reality`，允许发出事件与命令。
- `Phase 4`：定时器转化为统一命令或统一事件来源，不直接绕过主提交模型。
- `Phase 5`：事件分发。Reaction 负责将跨边界副作用写入命令缓冲，Observer 只读观察。
- `Phase 6`：命令提交点。统一落地 `spawn / destroy / timer / deferred side effects`。
- `Phase 7`：清理与统计。

这一定义的关键点不是阶段名，而是以下四条硬约束：

- 生命周期操作只有一种提交路径。
- 域阶段不读取其他域本帧刚写入的 `Reality`，除非未来明确升级为“阶段内多提交模型”。
- 事件分发中的世界修改不再通过“立即改 world”绕过提交模型。
- 所有影响后续可见性的变化都必须落在显式 commit point。

### Visibility Model

- `Belief`：仅实体本地可见，不进入外部快照。
- `Intent`：实体可写，域只读读取稳定快照。
- `Reality`：域可写，实体与域通过稳定快照读取。
- 宿主层调试 API 与框架内部语义解耦，不得反向定义业务真值。

### Determinism Model

以下顺序必须稳定：

- 活跃实体遍历顺序
- 域执行顺序
- 同类型事件处理器顺序
- 命令提交顺序
- 定时器到期处理顺序

“相同初始状态 + 相同输入 + 相同随机种子 => 相同执行轨迹”应当成为真实实现目标，而不只是文档口号。

## Issue Checklist

### A. Semantic Contract

#### Lifecycle 提交时机不统一

现状：

- 实体阶段末存在一次 `flush_pending`
- 域阶段末存在一次 `flush_pending`
- `Reaction` 可直接调用 `world.destroy`
- 定时器 `SelfDestruct` 直接修改生命周期

影响：

- 使用者难以判断同一帧内 spawn/destroy 的可见性
- 示例行为容易依赖实现细节
- 后续性能或并行改造时高概率返工

解决方案：

- 引入统一 `CommandBuffer`
- 将 `spawn / destroy / timer-triggered lifecycle / reaction side effects` 统一表示为命令
- 在固定 commit point 统一落地
- 将 `World::destroy` 这类立即修改路径下沉为内部命令助手或限制为宿主调试 API

#### Event 边界不清晰

现状：

- 文档强调事件负责跨边界传播
- 实现上 Reaction 直接拿到 `&mut World`

影响：

- Reaction 成为第二条隐式写路径
- Observer 的语义被动依赖 Reaction 已经修改后的 world

解决方案：

- 明确 Reaction 的 canonical 角色：只写命令缓冲，不直接改主世界
- Observer 保持严格只读
- 若保留 `&mut World` 形式，则必须在主文档中显式声明其同步副作用语义，并接受这会限制未来演进

推荐：

- 不保留同步修改主世界的 Reaction 语义，改为“Reaction -> command”

#### Timer 语义与主循环不一致

现状：

- 文档描述接近“通用定时事件”
- 实现只有 `SelfDestruct`

影响：

- 文档误导
- Timer 无法自然并入统一副作用模型

解决方案：

- 短期：承认 Timer 当前只是 lifecycle helper，并修正文档
- 中期：统一为 `Timer -> Command` 或 `Timer -> Event + Command`

### B. Determinism

#### Entity Tick 顺序不稳定

现状：

- 活跃实体来自 `HashMap` 遍历

影响：

- emit 顺序潜在漂移
- 测试、回放、录制结果不稳

解决方案：

- 将活跃实体主索引改为稳定序列结构，如 `Vec<EntityId>` + 侧表
- 或在 tick 前收集并按稳定规则排序

推荐：

- 用 `Vec<EntityId>` 维护活跃顺序，`HashMap<EntityId, EntityRecord>` 作为查找表

#### EntityId 代际回收未接线

现状：

- allocator 支持 `deallocate`
- world cleanup 不调用它

影响：

- generation 机制失效
- 槽位不复用，sparse 空洞长期增长

解决方案：

- 在统一 commit/cleanup 里接入 `allocator.deallocate`
- 为销毁后复用与 stale id 增加测试

### C. Performance

#### 双快照全量克隆

现状：

- 每步实体阶段构建一次快照
- 域阶段再构建一次快照
- 快照是复制 storage，而不是只读视图

影响：

- 每帧固定付出高复制成本
- 组件种类和实体数量增长时恶化明显

解决方案：

- Phase 1 保守方案：先保持语义不变，但显式缓存阶段快照，避免无意识重复构建
- Phase 2 结构方案：引入双缓冲 world 或版本化存储
- 长期方案：让 snapshot 成为“稳定视图”而非“全量副本”

推荐：

- 在语义收敛后优先评估双缓冲而不是继续优化 clone 细节

#### Event 总线偏重

现状：

- 事件存储为 `Arc<dyn Any + Send + Sync>`

影响：

- 单线程帧内分发也要承担原子引用计数与类型擦除开销

解决方案：

- 若框架目标保持单线程核心执行：改为更轻的 box/event node 表示
- 若未来要支持并行观察或跨线程汇聚：保留类型擦除，但重新评估 `Arc` 是否必要

#### Query API 推动低效模式

现状：

- 示例域大量采用 `collect ids -> repeated get_mut`

影响：

- 中间分配多
- 域实现复杂度上升
- 热路径写法容易退化

解决方案：

- 引入更强的 query API，例如多组件联合遍历或 staged read/write API
- 提供推荐模式，减少示例对低效写法的示范作用

#### 日志热路径存在无效格式化

现状：

- 一部分日志在级别关闭时仍先做 `format!`

影响：

- 每帧产生不必要分配

解决方案：

- 统一改成先 `enabled()` 再构造消息
- 对高频日志补轻量 helper

### D. Engineering Consistency

#### 文档与实现漂移

现状：

- `docs/duan-docs` 仍残留旧架构语义
- 注释中存在“Phase 5 执行”等与真实代码不符的表述

影响：

- 对外传达错误 contract
- 后续维护者依据旧文档继续扩散问题

解决方案：

- 指定单一主文档作为架构真值
- 为核心模块注释对齐真实行为
- 示例文档只展示 canonical contract，不再保留历史语义残留

#### “编译期安全”表述过度

现状：

- `DomainContext` 的 `Reads/Writes` 主要依赖 runtime panic

影响：

- 用户对 API 边界有误判

解决方案：

- 短期修正文案
- 中期再评估是否增加更强的 macro/trait 生成约束

## Optimization Phases

## Phase 0: Truth Alignment

目标：

- 写出单一 canonical contract
- 收敛主文档、模块注释和示例口径

产出：

- 架构真值文档
- 语义边界测试清单
- 文档漂移修复列表

完成标准：

- 能明确回答“某一类写操作在何时生效、谁能看见”
- 文档不再描述旧的字符串域模型或 `step_with` 语义

## Phase 1: Execution Model Unification

目标：

- 统一 lifecycle / timer / reaction side effect 提交路径

核心动作：

- 引入 `CommandBuffer`
- 取消立即修改主世界的隐式路径
- 固定 commit point
- 为 spawn/destroy/emit/timer visibility 建系统测试

完成标准：

- 生命周期与跨边界副作用只有一种 canonical 生效路径

## Phase 2: Determinism Hardening

目标：

- 让“可复现”成为真实实现属性

核心动作：

- 固定实体遍历顺序
- 明确定义事件与命令顺序
- 接通 ID 代际回收

完成标准：

- 同初始条件下，多次运行轨迹一致

## Phase 3: Performance Restructuring

目标：

- 在不破坏 canonical contract 的前提下降低主循环固定成本

核心动作：

- 重做 snapshot 表示
- 收紧事件总线表示
- 引入更好的 query API
- 修日志热路径

完成标准：

- 快照与事件成本不再线性放大到不可接受

## Phase 4: Externalization

目标：

- 将新架构作为对外可理解、可扩展的框架契约

核心动作：

- 更新 `docs/duan-docs`
- 对齐 examples
- 补测试和使用指南

完成标准：

- 新读者只看主文档和 example 就能理解真实执行语义

## Recommended Start Order

建议先做以下三件事：

### First Slice

- 写 canonical contract 文档，明确 step、snapshot、event、command、commit point
- 增加一组执行语义测试，锁定当前与目标之间的差异
- 设计并接入 `CommandBuffer` 的最小骨架，不立即全量替换所有调用点

原因：

- 这是所有后续优化的地基
- 可以先把“哪些行为是保证”固化下来，避免性能优化时改乱语义
- 改动范围可控，验证价值高

### Second Slice

- 固定实体顺序
- 接入 `EntityId` 回收
- 为确定性补回归测试

### Third Slice

- 重构 snapshot 策略
- 评估事件总线和 query API

## Risk Management

主要风险如下：

- 执行语义改造会影响 example 行为，需要先用测试固定边界
- 若在 canonical contract 未明确前直接优化 snapshot，极易返工
- 若继续保留 reaction 立即改主世界路径，会让未来并行化与确定性改造成本持续增加

规避方式：

- 每个 phase 先补边界测试，再改实现
- 先修 contract，再做性能
- 任何文档更新都必须以真实测试为依据

## Verification Strategy

每个 phase 都应包含以下验证方式：

- 行为测试：spawn/destroy/timer/event visibility
- 顺序测试：entity tick、event dispatch、command commit
- 回归测试：example 场景输出一致性
- 工程验证：`cargo fmt --all` 与 `cargo clippy --all-targets --all-features -- -D warnings`

## Success Criteria

当以下条件全部满足时，认为本轮架构优化完成：

- 架构真值与实现一致
- 生命周期和副作用只有一种 canonical 提交路径
- 关键执行顺序稳定可复现
- 快照与事件热路径具备进一步优化空间
- 文档和 example 不再传播历史语义残留
