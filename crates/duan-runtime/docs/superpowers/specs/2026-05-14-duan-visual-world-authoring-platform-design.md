# DUAN Visual World Authoring Platform Design

## Context

DUAN 当前核心已经稳定在 `World / Entity / Component / Domain / Event / Reaction` 这组运行时概念上，并通过 `Belief / Intent / Reality` 区分实体意图表达与域事实裁定。未来平台目标不是再增加一套“场景”“代理”或行业模型术语，而是在这些已有概念之上提供可视化建模能力：用户能够建立库、编辑 Component、装配 Entity、编辑 Domain、通过拖拽连线编排逻辑和算法，最终搭出一个可运行的 `World`。

本设计吸收旧规划中的可视化建模、插件接入、命令行验证、跨语言包装等方向，但重新收敛术语边界：

- `World` 是唯一运行对象；产品界面可以叫“场景”，但核心设计不新增 Scenario 概念。
- 库不是插件。库负责模型资产，插件负责输入-计算-输出的算法执行。
- 编排不是配置表，编排是图：节点、端口、连线、上下文权限和执行策略。
- Event / Reaction 仍是运行时机制，不作为用户建库时的主资产。

## Goal

建立一套面向可视化编辑的 DUAN 平台架构，使后续能够支持：

- 建立可复用的 Component / Entity / Domain 库。
- 在编辑 Component、Entity、Domain、World 时都使用拖拽连线图表达数据流与逻辑。
- 通过插件接入算法节点，插件只暴露端口契约与执行方式，不定义底层业务分类。
- 将可编辑 World 文件校验并装配成运行态 `World`。
- 为 CLI、桌面编辑器、跨语言调用和后续动态插件预留一致边界。

## Non-Goals

- 不把 Scenario、Agent、Task、Sensor、Physics 等上层术语写进核心模型。
- 不把 Event / Reaction 做成可拖拽库资产。
- 不要求第一阶段实现动态插件、脚本插件或远程插件，但设计必须能容纳它们。
- 不允许插件直接读写运行态 `World`、`Snapshot`、`CommandBuffer` 等内部结构。
- 不把编辑器的半成品状态直接塞进运行态 `World`。

## Core Model

### Runtime Core

`duan-core` 继续保持当前职责：

- `World`：运行态仿真世界。
- `Component`：数据。
- `Entity`：对象模板和实体 tick 入口，用于表达自身 `Belief / Intent`。
- `Domain`：事实裁定器，声明 reads / writes 并写入 `Reality`。
- `Event / Reaction / Observer`：运行时事件与响应机制。
- `Snapshot / Scheduler / CommandBuffer`：执行契约内部结构。

平台外层不能绕过 DUAN 的执行契约直接改写运行态状态。

### Library

库是模型资产集合，只包含 DUAN 已有建模概念：

```text
Library
├── ComponentDef
├── EntityDef
└── DomainDef
```

库回答“有什么可以建模”：

- 有哪些组件定义。
- 有哪些实体定义。
- 有哪些域定义。
- Entity 由哪些 Component 装配。
- Domain 读写哪些 Component。
- 这些资产在编辑器中如何展示、如何校验、如何实例化。

库不负责执行算法。库可以引用插件节点，但库本身不是插件。

### Plugin

插件是算法执行单元，解决“输入 -> 计算 -> 输出”：

```text
PluginPackage
├── backend
├── node_defs
└── executor
```

底层只按接入方式区分插件：

- Static：编译期接入。
- Dynamic Library：本地动态库接入。
- Script Runtime：脚本运行时接入。
- Remote Service：远程服务接入。
- External Process：独立进程接入。

底层不按“运动、决策、校验、转换、探测”等纵向业务语义分类。业务分类、标签、目录和图标都属于用户元数据，平台只存储并展示，不解释其语义。

### Graph

编排是图。图由节点、端口、连线和上下文组成：

```text
Graph
├── nodes
├── ports
├── edges
├── parameters
└── context
```

图中的基础节点类型保持少而稳定：

- Source：从当前上下文读取数据。
- PluginCall：调用插件暴露的输入输出节点。
- Sink：将结果写回当前上下文允许的位置。
- Constant / Parameter：常量和参数入口。
- Group：子图或复合节点。

业务节点类型不进入底层。一个 `PluginCall` 节点可以在用户分类中叫“积分算法”“策略选择”“指标计算”，但底层只知道它有输入端口、输出端口和执行器。

### World File

可编辑 World 文件是运行态 `World` 的保存形态，不是新的核心对象。它保存：

- World 元数据。
- 依赖的 Library 与 Plugin。
- Entity 实例及其 Component 实例值。
- 启用的 Domain 实例及参数。
- Component / Entity / Domain / World 各层图。
- 编辑器布局、显示分组和注释。
- 版本信息与迁移记录。

运行态 `Snapshot`、`EventBuffer`、`CommandBuffer`、调度缓存和 dirty 标记不进入 World 文件。

## Authoring Levels

### Component Authoring

编辑 Component 时，用户定义字段、类型、默认值、单位、显示信息和组件内部图。

Component 图的职责：

- 字段默认值计算。
- 字段派生。
- 单位换算。
- 字段约束和校验。
- 显示值计算。
- 数据归一化。

权限约束：

- 只能读写本组件实例字段。
- 不能访问 World。
- 不能跨实体读取。
- 不能裁定 `Reality`。

示例：

```text
[vx] ─┐
      ├─> [plugin: vector_length] ─> [speed]
[vy] ─┘
```

### Entity Authoring

编辑 Entity 时，用户装配 Component，并编辑实体行为图。Entity 图表达“这个实体如何更新自身认知和意图”。

Entity 定义包含：

- 必需 Component。
- 可选 Component。
- 默认 Component 值。
- Entity 参数。
- Entity tick 图。

Entity 图的职责：

- 组件默认值联动。
- 实体级校验。
- 实体参数映射。
- 读取自身组件和允许的快照输入。
- 产生自身 `Belief / Intent`。

权限约束：

- 可以读取自身组件。
- 可以读取执行契约允许的 Snapshot 数据。
- 只能写自身 `Belief / Intent`。
- 不能直接写 `Reality`。
- 不能直接 spawn / destroy，除非通过 DUAN 运行时允许的命令路径表达。

示例：

```text
[Health] ─────┐
[TargetBelief]├─> [plugin: choose_action] ─> [MoveIntent]
[Runtime.time]┘
```

### Domain Authoring

编辑 Domain 时，用户定义域的读写边界，并编辑事实裁定图。Domain 图表达“根据输入和算法如何裁定 Reality”。

Domain 定义包含：

- `reads` Component 集合。
- `writes` Component 集合。
- 参数 schema。
- `after` 依赖。
- Domain 图。

Domain 图的职责：

- 选择参与计算的实体集合。
- 从 Snapshot / Intent / Runtime / Parameter 读取输入。
- 调用插件节点。
- 合并输出。
- 写回授权的 `Reality`。
- 必要时发出运行时 Event。

权限约束：

- 输入来源必须落在 `reads` 或运行时上下文中。
- 输出写回必须落在 `writes` 中。
- 不能写其他 Domain 负责的 `Reality`。
- 插件不能绕过 Domain 直接访问 World。

示例：

```text
Domain: MovementDomain
writes: Position

[Position] ─┐
[Velocity] ─┼─> [plugin: integrate_motion] ─> [Position]
[dt] ───────┘
```

### World Authoring

编辑 World 时，用户创建 Entity 实例、配置 Component 实例值、启用 Domain、设置运行参数，并通过 World 图表达全局装配和运行输入输出。

World 图的职责：

- 创建和组织 Entity 实例。
- 配置 Domain 实例。
- 绑定全局参数。
- 管理初始化流程。
- 配置输出、日志、回放和批量运行。
- 组织编辑器视图中的空间布局、关系图和分组。

权限约束：

- World 图是装配层，不直接改写运行帧内事实。
- 运行开始前通过 Runner 构建 `World`。
- 运行中状态变化必须服从 `World::step` 执行契约。

## Plugin System

### Node Contract

插件暴露的是可执行节点：

```text
NodeDef
├── id
├── display_name
├── inputs
├── outputs
├── params_schema
├── execution_mode
├── state_policy
└── metadata
```

端口必须有稳定类型：

- 标量：bool、int、float、string。
- 结构：record、tuple、vector。
- 列表：array、batch。
- 时间：duration、timestamp。
- 枚举：enum。
- 引用：entity id、component key，仅作为数据值，不暴露内部指针。

`metadata` 可以包含 category、tags、icon、group，但底层不解释它们。

### Execution Mode

节点执行模式描述如何调用：

- Single：单输入单输出。
- PerEntity：逐实体调用。
- Batch：批量输入、批量输出。
- Stateful：节点持有内部状态。
- Async：异步执行。
- Streaming：流式输入输出。

第一阶段可以只实现 Single / PerEntity / Batch，但 schema 需要预留后续模式。

### Backend

插件接入方式独立于节点语义：

```text
PluginBackend
├── Static
├── DynamicLibrary
├── ScriptRuntime
├── RemoteService
└── ExternalProcess
```

不同 backend 只影响加载、调用、错误隔离、性能和部署，不改变图语义。

### Error Contract

插件执行不能 panic 破坏整个运行器。插件调用必须返回结构化结果：

```text
PluginResult
├── outputs
├── warnings
├── metrics
└── error
```

图上下文决定错误策略：

- Component 图：标记字段校验失败。
- Entity 图：跳过本实体 tick 或写入默认 Intent。
- Domain 图：失败当前 World、跳过实体、使用上一值或发出 Event。
- World 图：停止构建、跳过初始化步骤或记录诊断。

## Validation

验证系统是平台核心能力，应由 CLI、Editor、Runner 共用。

### Library Validation

- Component 字段类型、默认值、单位和约束合法。
- Entity 必需组件存在。
- Entity 可选组件引用合法。
- Domain reads / writes 引用合法 Component。
- Domain writes 不在同一运行组合中冲突。
- 图引用的插件节点存在。
- 图端口类型匹配。

### Plugin Validation

- 插件包可加载。
- NodeDef 唯一且 schema 完整。
- 输入输出端口类型可序列化。
- backend 能力支持声明的 execution mode。
- 版本与 World / Library 要求兼容。

### Graph Validation

- 必填输入端口已连接。
- 输出端口有合法去向。
- Source / Sink 权限符合 GraphContext。
- 不存在非法环。
- Batch 与单实体 shape 匹配。
- 输出写回不会越过 Component / Entity / Domain / World 权限。
- 错误策略完整。

### World Validation

- 依赖库和插件可解析。
- Entity 实例引用合法 EntityDef。
- Component 实例满足 EntityDef 装配规则。
- Component 值符合字段 schema。
- Domain 实例参数合法。
- Domain 调度依赖无环。
- World 文件版本可迁移。

验证结果必须定位到编辑器对象：节点、端口、连线、字段、实体实例、域实例或 World 配置项。

## DSL and Project Layout

可视化编辑器需要 DSL，因为编辑器保存的不是运行态 `World`，而是可读、可校验、可迁移的 World 描述。DSL 的目标不是创造新运行模型，而是把 Library、Plugin、Graph 和 WorldFile 落成稳定文件格式。没有 UI 时，CLI 也能读取这些文件、完成验证、构建并运行 `World`。

### Format Choice

第一阶段建议使用 YAML 作为人工编辑格式，同时定义等价 JSON schema：

- YAML 适合手写、审查和小型示例。
- JSON schema 适合验证、编辑器表单生成和跨语言工具。
- 运行器内部应先解析为强类型 IR，再构建 `World`，不要让运行逻辑直接依赖 YAML 结构。

文件扩展名建议使用 `.duan.yaml`。如果后续需要二进制打包格式，可在 package 层生成 `.duanpkg`，但源文件仍保持文本化。

### Project Structure

一个可由 CLI 直接运行的 DUAN 工程建议采用以下结构：

```text
my-duan-project/
├── duan.project.yaml
├── libraries/
│   └── base/
│       ├── library.duan.yaml
│       ├── components/
│       │   ├── position.duan.yaml
│       │   └── velocity.duan.yaml
│       ├── entities/
│       │   └── moving_object.duan.yaml
│       └── domains/
│           └── movement.duan.yaml
├── plugins/
│   └── math/
│       └── plugin.duan.yaml
├── worlds/
│   └── demo.duan.yaml
└── runs/
    └── .gitkeep
```

目录职责：

- `duan.project.yaml`：工程入口，声明库、插件、默认 World 和输出目录。
- `libraries/`：模型资产库，只包含 Component / Entity / Domain 定义。
- `plugins/`：算法插件声明，只描述接入方式、节点端口和执行入口。
- `worlds/`：可运行 World 文件，保存实体实例、组件值、启用域和图装配。
- `runs/`：运行输出目录，保存日志、快照、事件、指标和报告。

### Project File

`duan.project.yaml` 负责让 CLI 找到一切：

```yaml
schema: duan.project/v1
id: demo_project
name: Demo Project

libraries:
  - path: libraries/base/library.duan.yaml

plugins:
  - path: plugins/math/plugin.duan.yaml

defaults:
  world: worlds/demo.duan.yaml
  output_dir: runs
```

CLI 默认从当前目录向上查找 `duan.project.yaml`。用户也可以显式传入 `--project <path>`。

### Library Manifest

库清单只描述模型资产入口：

```yaml
schema: duan.library/v1
id: base
version: 0.1.0
name: Base Library

components:
  - components/position.duan.yaml
  - components/velocity.duan.yaml

entities:
  - entities/moving_object.duan.yaml

domains:
  - domains/movement.duan.yaml
```

库可以依赖其他库，但依赖必须显式声明，不能通过文件扫描隐式引入。

### Component DSL

Component 文件描述字段、类型、语义种类和组件内部图：

```yaml
schema: duan.component/v1
id: base.position
name: Position
kind: Reality

fields:
  x:
    type: f64
    default: 0.0
    unit: m
  y:
    type: f64
    default: 0.0
    unit: m

graph:
  nodes: []
  edges: []
```

`kind` 只能是 `Belief`、`Intent` 或 `Reality`。组件图只能读写本组件字段。

### Entity DSL

Entity 文件描述组件装配和实体行为图：

```yaml
schema: duan.entity/v1
id: base.moving_object
name: Moving Object

components:
  required:
    - base.position
    - base.velocity
  optional: []

params:
  decision_interval:
    type: f64
    default: 1.0

graph:
  context: entity
  nodes: []
  edges: []
```

Entity 图输出只能写自身 `Belief / Intent`。如果图中尝试写 `Reality`，validator 必须报错。

### Domain DSL

Domain 文件描述事实裁定边界和域图：

```yaml
schema: duan.domain/v1
id: base.movement
name: Movement

reads:
  - base.position
  - base.velocity

writes:
  - base.position

after: []

params:
  max_step:
    type: f64
    default: 10.0

graph:
  context: domain
  selection:
    entities_with:
      - base.position
      - base.velocity
  nodes:
    - id: position
      kind: source
      source:
        component: base.position
    - id: velocity
      kind: source
      source:
        component: base.velocity
    - id: dt
      kind: source
      source:
        runtime: delta_time
    - id: integrate
      kind: plugin_call
      plugin: math.integrate_motion
    - id: next_position
      kind: sink
      sink:
        component: base.position
  edges:
    - from: position.value
      to: integrate.position
    - from: velocity.value
      to: integrate.velocity
    - from: dt.value
      to: integrate.delta_time
    - from: integrate.next_position
      to: next_position.value
```

Domain 图的 `sink.component` 必须属于 `writes`。`source.component` 必须属于 `reads`，除非来源是 Runtime、Parameter 或 Constant。

### Plugin DSL

Plugin 文件描述算法节点和接入方式：

```yaml
schema: duan.plugin/v1
id: math
version: 0.1.0
name: Math Nodes

backend:
  kind: static
  entry: duan_plugins_math::register

nodes:
  - id: math.integrate_motion
    name: Integrate Motion
    mode: per_entity
    inputs:
      position:
        type: record
        fields:
          x: f64
          y: f64
      velocity:
        type: record
        fields:
          x: f64
          y: f64
      delta_time:
        type: f64
    outputs:
      next_position:
        type: record
        fields:
          x: f64
          y: f64
```

插件 DSL 不声明业务分类。`metadata.category`、`tags`、`icon` 等可以存在，但只用于编辑器展示。

### World DSL

World 文件描述一次具体装配：

```yaml
schema: duan.world/v1
id: demo_world
name: Demo World

libraries:
  - base@0.1.0

plugins:
  - math@0.1.0

time:
  delta_time: 0.016
  duration: 10.0

entities:
  - id: object_001
    def: base.moving_object
    components:
      base.position:
        x: 0.0
        y: 0.0
      base.velocity:
        x: 1.0
        y: 0.0

domains:
  - def: base.movement
    enabled: true
    params:
      max_step: 10.0

outputs:
  snapshots:
    every_steps: 1
    path: runs/demo_world/snapshots.jsonl
  events:
    path: runs/demo_world/events.jsonl
  logs:
    path: runs/demo_world/run.log
```

World 文件不保存运行态 `Snapshot` 或 `CommandBuffer`。如果需要断点恢复，应另行定义 `duan.run-state/v1`。

### CLI Minimum Flow

第一阶段即使没有可视化编辑器，也应支持以下命令：

```text
duan project validate
duan library inspect libraries/base/library.duan.yaml
duan plugin inspect plugins/math/plugin.duan.yaml
duan world validate worlds/demo.duan.yaml
duan world run worlds/demo.duan.yaml
duan world step worlds/demo.duan.yaml --steps 1
```

最小运行流程：

```text
read duan.project.yaml
load library manifests
load component/entity/domain files
load plugin manifests
load world file
validate project/library/plugin/world/graph
compile graph IR
instantiate runtime World
run or step
write outputs under runs/
```

### File Format Rules

- 每个文件必须有 `schema` 字段。
- 所有可引用对象必须有全局稳定 `id`。
- 跨文件引用必须使用全名，例如 `base.position`。
- 版本依赖必须显式写入，不依赖目录扫描。
- 图节点 `id` 只在当前图内唯一。
- 图端口引用使用 `node.port`。
- YAML 文件是源格式，编辑器不得保存只适合 UI 的隐式状态。
- 编辑器布局可以保存，但必须放在 `editor` 命名空间下，不参与运行语义。
- CLI 运行输出必须进入 `runs/`，不能污染库、插件和 World 源文件。

## Runner

Runner 负责从可编辑 World 文件构建运行态 `World`：

```text
load WorldFile
load Libraries
load Plugins
validate
compile graphs
instantiate Entity and Component bundles
instantiate Domain graphs
register required runtime handlers
build World
step / run / pause / resume
collect snapshots / events / logs / metrics
```

Runner 不应让插件直接访问运行态 `World`。Domain 图执行时，Runner 或生成的 Domain adapter 负责：

- 按 selection 收集输入。
- 调用插件节点。
- 检查输出。
- 通过 `DomainContext` 写回授权 Reality。

Entity 图执行时，Runner 或生成的 Entity adapter 负责：

- 读取自身组件和允许的快照输入。
- 调用插件节点。
- 写回自身 Belief / Intent。

## Editor

编辑器围绕四类编辑界面展开：

- Component Editor：字段、约束、组件图。
- Entity Editor：组件装配、默认值、实体图。
- Domain Editor：读写边界、域参数、事实裁定图。
- World Editor：实例装配、Domain 启用、全局运行参数、输出和回放配置。

通用交互：

- 左侧资产库：Component / Entity / Domain / Plugin Node。
- 中间图编辑区：节点、端口、连线、分组。
- 右侧属性面板：字段值、参数、端口 schema、错误策略。
- 底部诊断区：校验错误、运行日志、事件、性能指标。

编辑器只编辑 World 文件和 Library 文件，不直接操作运行态 `World`。运行预览通过 Runner 创建独立运行实例。

## CLI and FFI

CLI 应作为最早可落地的非 UI 入口：

```text
duan library inspect <path>
duan plugin inspect <path>
duan world validate <world-file>
duan world run <world-file>
duan world step <world-file>
duan world migrate <world-file>
duan package library <path>
duan package plugin <path>
```

FFI / .NET 包装层只暴露稳定数据边界：

- 加载库。
- 加载插件。
- 验证 World 文件。
- 构建运行实例。
- step / run / pause / resume。
- 获取快照、事件、日志和诊断。

FFI 不直接暴露 Rust 泛型、`DomainContext`、`Snapshot` 内部结构或插件内部指针。

## Phasing

### Foundation

- 定义 `ComponentDef / EntityDef / DomainDef`。
- 定义 `PluginPackage / NodeDef / PortDef`。
- 定义 `Graph / GraphContext / Edge`。
- 定义 World 文件 schema。
- 实现只读 validator。

### Static Execution

- 支持 Static backend 插件节点。
- 支持 Component / Entity / Domain 三类图的最小执行。
- 支持 World 文件构建运行态 `World`。
- 提供 CLI validate / run。

### Visual Authoring

- 建立 Component / Entity / Domain / World 四类编辑器。
- 支持拖拽节点、连线、属性面板和实时校验。
- 支持运行预览和快照查看。

### Plugin Expansion

- 引入 DynamicLibrary backend。
- 引入 ScriptRuntime backend。
- 引入 RemoteService / ExternalProcess backend。
- 增加插件性能指标、错误隔离和版本迁移。

### Platform Integration

- 提供 FFI / .NET 包装层。
- 支持库和插件打包。
- 支持 World 版本迁移。
- 支持批量实验、回放、报告和外部系统集成。

## Design Rules

- 核心术语只保留 `World / Entity / Component / Domain` 等 DUAN 现有概念。
- Library 和 Plugin 必须分开：库负责模型资产，插件负责执行节点。
- Plugin 底层只按接入方式分类，业务分类由用户元数据决定。
- 编排是图，不是纯配置表。
- Component、Entity、Domain、World 都有各自图，但图权限不同。
- Event / Reaction 是运行机制，不是建库主资产。
- 运行态 `World` 不承担编辑器半成品状态。
- 所有图执行必须服从 DUAN 的 `Belief / Intent / Reality` 和 `World::step` 契约。
