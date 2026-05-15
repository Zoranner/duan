# DUAN Runtime Documentation

DUAN runtime 是一个面向复杂规则推演的 Rust 仿真运行时内核。它提供世界容器、实体与组件存储、域调度、事件分发、快照读取、时间推进和生命周期命令等基础设施；具体业务规则由用户实现。

这套文档只覆盖 runtime 层：一个 `World` 内部如何执行、如何读写组件、如何调度域、如何处理事件和生命周期。

包作者体验、scenario manifest、scenario project、runner、editor 和交付属于外层 DUAN 平台文档，不在 runtime 文档内定义。

## 当前定位

DUAN 适合体系仿真、任务推演、调度仿真和规则驱动性能仿真等需要“过程可解释、结果可复现、规则边界清楚”的工程系统。

## 推荐阅读顺序

- [架构概览](./architecture/overview.md) — 先了解 `World`、`Storage`、`Scheduler`、事件和快照如何组成运行时。
- [执行契约](./architecture/execution-contract.md) — 明确每一帧的阶段、可见性和命令提交时机。
- [组件](./concepts/component.md) — 理解 `Belief`、`Intent`、`Reality` 三类数据语义。
- [实体](./concepts/entity.md) — 理解实体如何提供初始组件并在 `tick()` 中表达意图。
- [域](./concepts/domain.md) — 学会通过 `Reads`、`Writes`、`After` 声明规则边界。
- [事件](./concepts/event.md) — 理解 `Reaction` 与 `Observer` 的区别。

## 核心概念

- [实体](./concepts/entity.md) — 仿真对象模板、初始组件和实体阶段行为。
- [组件](./concepts/component.md) — 数据单元与三类语义。
- [域](./concepts/domain.md) — 权威计算单元、读写边界和调度依赖。
- [事件](./concepts/event.md) — 已发生变化的表达与处理。
- [时间](./concepts/time.md) — 仿真时间与定时器。
- [生命周期](./concepts/lifecycle.md) — 生成、活跃、销毁和清理。

## 架构

- [架构概览](./architecture/overview.md) — 职责分层、系统组成与数据流。
- [执行契约](./architecture/execution-contract.md) — 运行时阶段、快照可见性和命令提交语义。
- [仿真循环](./architecture/simulation-loop.md) — 每帧执行流程。
- [设计哲学](./architecture/philosophy.md) — 权威域架构的核心思想与设计权衡。

## 使用指南

- [手写 World 装配](./guides/manual-world-setup.md) — 不使用平台 manifest 时，如何用 Rust 装配世界、域和初始实体。
- [自定义域](./guides/custom-domain.md) — 如何实现自定义域。
- [自定义组件](./guides/custom-component.md) — 如何定义组件。
- [惯用法](./guides/idioms.md) — 常见建模和热路径写法。
- [测试域逻辑](./guides/testing.md) — 在测试中构建世界并断言组件、事件和生命周期。

## 参考

- [术语表](./reference/glossary.md) — 当前公开模型中的核心术语。
- [性能说明](./reference/performance.md) — v0.1 基准结果与性能解读口径。
- [决策记录](./reference/decisions.md) — 历史设计记录，仅作背景参考，不优先于当前 API 文档和执行契约。
