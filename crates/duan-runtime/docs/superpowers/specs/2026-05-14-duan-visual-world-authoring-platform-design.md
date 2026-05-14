# DUAN Visual World Authoring Platform Design

## Context

DUAN 当前核心已经稳定在 `World / Entity / Component / Domain / Event / Reaction` 这组运行时概念上，并通过 `Belief / Intent / Reality` 区分实体意图表达与域事实裁定。未来平台目标不是新增一套“场景”“代理”或行业模型术语，而是在这些已有概念之上提供可视化建模能力：用户能够建立库、编辑 Component、装配 Entity、编辑 Domain、通过拖拽连线编排逻辑和算法，最终搭出一个可运行的 `World`。

本轮设计的关键修正是：编辑完成后的产物不能只是 Rust 代码，也不能要求 CLI 再走 Cargo 编译才能运行。可视化编辑器保存的文件必须是 CLI 能够直接解析、校验、编译为受控 IR 并执行的 DUAN 模型源文件。

因此主线调整为：

- `.duan` 文件是 Component / Entity / Domain / Plugin / World 的权威源。
- 编辑器直接读写 `.duan` 文件。
- `duan-cli` 直接解析 `.duan` 文件，校验后编译为 DUAN IR 并运行。
- Rust 是 runtime / CLI / 高性能插件实现语言，不是编辑结果的必经生成目标。

## Goals

- 建立可复用的 Component / Entity / Domain 库。
- Component / Entity / Domain 都能通过结构化 `.duan` 文件定义和可视化编辑。
- Entity / Domain 的逻辑通过受控编排表达，支持输入、输出、条件、循环和插件调用。
- Plugin 只定义算法节点的端口、参数和接入方式；复杂计算由插件执行。
- World 文件直接引用库资产，配置实体实例、组件初值、启用 Domain、时间和输出。
- CLI 在没有可视化编辑器、没有生成 Rust 的情况下也能直接 validate / run。

## Non-Goals

- 不把 Scenario、Agent、Task、Sensor、Physics 等上层术语写进核心模型。
- 不把 Event / Reaction 做成库资产；事件仍由运行逻辑在需要的位置发出，Reaction 仍是运行机制。
- 不把 DUAN DSL 做成通用编程语言；复杂算法必须进入 Plugin。
- 不允许 Plugin 直接读写运行态 `World`、`Snapshot`、`CommandBuffer` 等内部结构。
- 不把编辑器的半成品状态塞进运行态 `World`。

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

库不负责执行算法。库可以引用 Plugin 节点，但库本身不是 Plugin。

### Plugin

Plugin 是算法执行单元，解决“输入 -> 计算 -> 输出”：

```text
Plugin
├── backend
├── node_defs
└── executor
```

底层只按接入方式区分 Plugin：

- Builtin：内置节点。
- Rust：Rust 实现的本地节点。
- Dynamic Library：本地动态库接入。
- Script Runtime：脚本运行时接入。
- Remote Service：远程服务接入。
- External Process：独立进程接入。

底层不按“运动、决策、校验、转换、探测”等纵向业务语义分类。业务分类、标签、目录和图标都属于用户元数据，平台只存储并展示，不解释其语义。

## DUAN DSL

DUAN DSL 是专用模型描述语言，不是通用编程语言。它由三部分组成：

```text
DUAN DSL
├── 模型结构：Component / Entity / Domain / Plugin / World
├── 受控编排：节点、端口、连线、条件、循环、写回
└── 小表达式：常量、字段引用、比较、布尔组合、基础算术
```

设计要求：

- 人可以阅读和少量手写。
- 编辑器可以无损读写。
- CLI 可以直接解析、校验和执行。
- 格式化、高亮、诊断和自动补全可以按 DSL 自己的语法实现。
- 复杂算法不写在 DSL 里，只通过 Plugin 节点调用。

语法建议采用 KDL 风格的结构化文本，但文件扩展名固定为 `.duan`。这里的重点不是引入 KDL 作为产品术语，而是采用“节点 + 属性 + 子块”的清晰结构。

## Project Layout

假设本地已经安装 `duan-cli`，一个普通仿真工程建议采用以下结构：

```text
my-simulation/
├── duan.toml
├── libraries/
│   └── base/
│       ├── library.duan
│       ├── components/
│       │   ├── position.duan
│       │   └── velocity.duan
│       ├── entities/
│       │   └── moving_object.duan
│       ├── domains/
│       │   └── movement.duan
│       └── plugins/
│           └── math.duan
├── worlds/
│   └── demo.world.duan
├── runs/
│   └── .gitkeep
└── README.md
```

目录职责：

- `duan.toml`：工程入口，声明库路径、默认 World、输出目录和 CLI 选项。
- `libraries/`：模型资产库，每个库包含 Component / Entity / Domain / Plugin 定义。
- `worlds/`：可运行 World 文件，保存实体实例、组件初值、启用 Domain、时间和输出。
- `runs/`：CLI 运行输出，包括日志、快照、事件和指标。

`duan.toml` 只做工程入口，不表达模型逻辑：

```toml
[project]
id = "my-simulation"
name = "My Simulation"

[libraries]
base = "libraries/base/library.duan"

[defaults]
world = "worlds/demo.world.duan"
output_dir = "runs"
```

## File Formats

### Library File

`library.duan` 描述库元数据和资产入口：

```duan
library "base" version="0.1.0" name="Base Library" {
  components {
    use "components/position.duan"
    use "components/velocity.duan"
  }

  entities {
    use "entities/moving_object.duan"
  }

  domains {
    use "domains/movement.duan"
  }

  plugins {
    use "plugins/math.duan"
  }
}
```

库文件不隐式扫描目录，所有入口显式声明，方便校验、迁移和打包。

### Component File

Component 文件定义字段、类型、默认值、单位、约束和显示信息：

```duan
component "base.Position" name="Position" kind=Reality {
  field "x" type=f64 default=0.0 unit="m"
  field "y" type=f64 default=0.0 unit="m"

  validate {
    check "finite_x" expr="is_finite(x)"
    check "finite_y" expr="is_finite(y)"
  }
}
```

规则：

- `kind` 只能是 `Belief`、`Intent` 或 `Reality`。
- 字段类型必须来自 DUAN 类型系统。
- Component 内部只允许字段级约束、小表达式和显示元数据。
- Component 不能读取 World，不能跨 Entity 读取，不能裁定 `Reality`。

### Entity File

Entity 文件定义组件装配、参数和 tick 编排：

```duan
entity "base.MovingObject" name="Moving Object" {
  components {
    require "base.Position"
    require "base.Velocity"
    optional "base.Health"
  }

  params {
    param "decision_interval" type=f64 default=1.0
  }

  tick {
    source "health" component="base.Health"
    branch "alive" when="health.value > 0.0" {
      true {
        call "choose" plugin="base.choose_action" {
          input "position" from=component("base.Position")
          input "velocity" from=component("base.Velocity")
          output "intent" to=intent("base.MoveIntent")
        }
      }
      false {
        noop
      }
    }
  }
}
```

规则：

- Entity 可以装配多个 Component。
- Entity tick 可以读取自身 Component 和执行契约允许的 Snapshot 数据。
- Entity tick 只能写自身 `Belief / Intent`。
- Entity 不能直接写 `Reality`。
- Entity 不能直接 spawn / destroy，除非通过 DUAN 运行时允许的命令路径表达。

### Domain File

Domain 文件定义事实裁定边界、参数、依赖和 compute 编排：

```duan
domain "base.Movement" name="Movement" {
  reads {
    component "base.Position"
    component "base.Velocity"
    intent "base.MoveIntent"
  }

  writes {
    component "base.Position"
  }

  after {}

  params {
    param "max_step" type=f64 default=10.0
  }

  compute {
    for_each "entity" with=["base.Position", "base.Velocity"] {
      call "integrate" plugin="base.integrate_motion" {
        input "position" from=component("base.Position")
        input "velocity" from=component("base.Velocity")
        input "dt" from=runtime("delta_time")
        output "next_position" to=local("next")
      }

      branch "can_move" when="distance(component('base.Position'), local('next')) <= param('max_step')" {
        true {
          write component="base.Position" from=local("next")
        }
        false {
          call "clamp" plugin="base.clamp_position" {
            input "position" from=local("next")
            output "position" to=component("base.Position")
          }
        }
      }
    }
  }
}
```

规则：

- Domain 的输入必须来自 `reads` 或运行时上下文。
- Domain 的写回必须落在 `writes` 中。
- Domain 不能写其他 Domain 负责的 `Reality`。
- Plugin 不能绕过 Domain 直接访问 World。
- Domain 可以在逻辑中发出 Event，但 Event 不是库资产。

### Plugin File

Plugin 文件描述算法节点、端口、参数和接入方式：

```duan
plugin "base.math" name="Math Nodes" {
  backend Rust crate="duan_plugins_base" entry="register"

  node "base.integrate_motion" name="Integrate Motion" mode=PerEntity {
    input "position" type=record("base.Position")
    input "velocity" type=record("base.Velocity")
    input "dt" type=f64

    output "next_position" type=record("base.Position")
  }

  node "base.clamp_position" name="Clamp Position" mode=Single {
    input "position" type=record("base.Position")
    output "position" type=record("base.Position")
  }
}
```

规则：

- Plugin 不定义业务纵向分类。
- `metadata` 可以包含 category、tags、icon、group，但底层不解释它们。
- Plugin 节点只能通过输入输出端口交换数据。
- Plugin 执行失败必须返回结构化错误，不能破坏 Runner。

### World File

World 文件描述一次可运行装配：

```duan
world "demo" name="Demo World" {
  use library="base"

  time {
    delta_time 0.016
    duration 10.0
  }

  entity "object_001" def="base.MovingObject" {
    component "base.Position" {
      x 0.0
      y 0.0
    }

    component "base.Velocity" {
      x 1.0
      y 0.0
    }
  }

  domain "movement" def="base.Movement" {
    param "max_step" 10.0
  }

  outputs {
    snapshots "runs/demo/snapshots.jsonl"
    events "runs/demo/events.jsonl"
    logs "runs/demo/run.log"
  }
}
```

规则：

- World 是运行态 `World` 的保存形态，不是新核心术语。
- World 文件只保存装配、参数、时间和输出。
- World 文件可以保存编辑器布局，但必须放在 `editor` 命名空间下，不参与运行语义。
- World 文件不保存运行态 `Snapshot`、`EventBuffer`、`CommandBuffer`、调度缓存或 dirty 标记。

## Orchestration

Entity / Domain 的逻辑由受控编排表达。编排结构包含：

- Source：从当前上下文读取数据。
- PluginCall：调用 Plugin 节点。
- Sink / Write：写回当前上下文允许的位置。
- Constant / Parameter：常量和参数入口。
- Branch：条件分支。
- Switch：枚举、字符串或整数分支。
- Loop：有边界的循环，例如 `for_each`、`while`、`repeat`。
- Merge / Sequence / Group：合并分支、顺序组织和复合节点。

控制规则：

- 每个可执行逻辑块必须有确定入口。
- 数据传递和执行顺序必须明确。
- 条件表达式必须使用受控表达式语言。
- 循环必须有可验证边界，例如集合输入、最大迭代次数或显式终止条件。
- 同一输入下执行顺序必须可复现。
- 写回位置不能越过 Entity / Domain 权限边界。

这套编排既可以由人少量手写，也可以由编辑器以节点、端口和连线形式展示。编辑器保存时仍落回 `.duan` 文件，CLI 不依赖编辑器即可执行。

## Expression Model

DUAN DSL 内置小表达式，只服务于条件、简单计算、参数映射和字段校验。

允许：

- 字面量：bool、int、float、string。
- 字段引用：`health.value`。
- 上下文引用：`component('base.Position')`、`intent('base.MoveIntent')`、`param('max_step')`、`runtime('delta_time')`、`local('next')`。
- 比较：`==`、`!=`、`<`、`<=`、`>`、`>=`。
- 布尔组合：`and`、`or`、`not`。
- 基础算术：`+`、`-`、`*`、`/`。
- 少量内置纯函数：`is_finite`、`min`、`max`、`clamp`、`distance`。

不允许：

- 任意函数定义。
- 文件、网络、系统调用。
- 反射或动态类型访问。
- 无限递归。
- 直接访问运行态内部结构。

表达式能力不够时，必须封装为 Plugin 节点。

## CLI Flow

CLI 是第一阶段最重要的非 UI 入口：

```text
duan validate
duan validate worlds/demo.world.duan
duan run
duan run worlds/demo.world.duan
duan step worlds/demo.world.duan --steps 1
duan inspect library base
duan inspect world worlds/demo.world.duan
duan format
duan format worlds/demo.world.duan
```

最小运行流程：

```text
read duan.toml
load library.duan
load component/entity/domain/plugin files
load world.duan
parse to AST
validate references, types, permissions, orchestration, plugin ports
compile to DUAN IR
instantiate runtime World
run step loop
write outputs under runs/
```

CLI 不需要生成 Rust 才能运行。后续可以增加 `duan compile --target rust` 或 `duan package`，但它们是优化和发布能力，不是运行前提。

## DUAN IR

DUAN IR 是 CLI 和 Runner 的内部强类型表示，不作为用户手写格式。

```text
DUAN IR
├── ComponentSchema
├── EntitySchema
├── DomainSchema
├── PluginNodeSchema
├── WorldConfig
├── LogicPlan
└── RuntimePlan
```

职责：

- 消除文本语法细节。
- 解析所有引用。
- 固化类型、端口和权限。
- 将 Entity tick 和 Domain compute 编译为可解释执行计划。
- 为错误定位保留 source span，能回到文件、行列、节点和端口。

IR 可以被解释执行，也可以在后续阶段作为代码生成、缓存、打包和跨语言调用的基础。

## Runner

Runner 负责从 DUAN IR 构建运行态 `World`：

```text
load DUAN IR
instantiate Component storage
instantiate Entity definitions and tick plans
instantiate Domain definitions and compute plans
load Plugin executors
build World
step / run / pause / resume
collect snapshots / events / logs / metrics
```

Runner 不应让 Plugin 直接访问运行态 `World`。Entity 编排只能通过 Entity 执行上下文读取自身数据并写 `Belief / Intent`。Domain 编排只能通过 Domain 执行上下文读取声明输入并写回授权 `Reality`。

## Validation

验证系统由 CLI、Editor、Runner 共用。

### Syntax Validation

- `.duan` 文件语法合法。
- 关键节点、属性和子块完整。
- 字符串、数字、枚举和表达式能解析。
- 每个错误都有文件、行列和对象路径。

### Library Validation

- Component 字段类型、默认值、单位和约束合法。
- Entity 必需 Component 存在。
- Entity 可选 Component 引用合法。
- Domain reads / writes 引用合法 Component。
- Domain writes 不在同一运行组合中冲突。
- Plugin 节点存在且端口 schema 完整。

### Orchestration Validation

- 必填输入端口已连接。
- 输出端口有合法去向。
- Source / Sink 权限符合当前上下文。
- 数据边不存在非法环。
- 控制流循环只能通过受控 Loop 表达。
- Branch / Switch / Loop 的条件端口类型合法。
- Loop 必须声明集合输入、最大迭代次数或显式终止条件。
- 输出写回不会越过 Entity / Domain / World 权限。
- 错误策略完整。

### World Validation

- 依赖库可解析。
- Entity 实例引用合法 EntityDef。
- Component 实例满足 EntityDef 装配规则。
- Component 值符合字段 schema。
- Domain 实例参数合法。
- Domain 调度依赖无环。
- World 文件版本可迁移。

## Editor

编辑器直接读写 `.duan` 文件，并围绕四类编辑器展开：

- Component Editor：字段、类型、默认值、单位、约束、显示信息。
- Entity Editor：Component 装配、参数、tick 编排。
- Domain Editor：reads / writes / after、参数、compute 编排。
- World Editor：Entity 实例、Component 初值、Domain 启用、时间和输出。

通用交互：

- 左侧资产库：Component / Entity / Domain / Plugin Node。
- 中间编辑区：结构表单、图编排画布或 World 装配视图。
- 右侧属性面板：字段值、参数、端口 schema、错误策略。
- 底部诊断区：校验错误、运行日志、事件和性能指标。

编辑器不直接操作运行态 `World`。运行预览通过 CLI / Runner 创建独立运行实例。

## CLI and FFI

FFI / .NET 包装层只暴露稳定数据边界：

- 加载 DUAN 工程。
- 加载库和 World。
- 验证 `.duan` 文件。
- 编译 DUAN IR。
- 构建运行实例。
- step / run / pause / resume。
- 获取快照、事件、日志和诊断。

FFI 不直接暴露 Rust 泛型、`DomainContext`、`Snapshot` 内部结构或 Plugin 内部指针。

## Tooling

DUAN DSL 必须配套工具，否则用户不可用：

- `duan format`：稳定格式化 `.duan` 文件。
- `duan validate`：命令行校验。
- `duan inspect`：查看库、World、Plugin 节点和 IR 摘要。
- 语法高亮：VS Code / 编辑器插件。
- 诊断协议：文件、行列、对象路径、错误码、修复建议。
- 版本迁移：`duan migrate` 将旧 schema 升级到新 schema。

第一阶段至少需要 formatter、parser、validator、inspect 和 run。

## Phasing

### Foundation

- 定义 DUAN DSL 语法、AST、source span 和 formatter。
- 定义 DUAN 类型系统和表达式子集。
- 定义 Component / Entity / Domain / Plugin / World schema。
- 实现 parser、syntax validator 和 `duan format`。

### Static Execution

- 实现 AST 到 DUAN IR 的编译。
- 实现 Entity tick 和 Domain compute 的解释执行。
- 支持 Builtin / Rust Plugin backend 的最小节点调用。
- 支持 `duan validate`、`duan run`、`duan step`。

### Visual Authoring

- 建立 Component / Entity / Domain / World 编辑器。
- 支持拖拽 Entity、挂载 Component、启用 Domain、属性面板和实时校验。
- 支持 Entity / Domain 编排图编辑，并保存回 `.duan`。
- 支持运行预览和快照查看。

### Plugin Expansion

- 引入 DynamicLibrary backend。
- 引入 ScriptRuntime backend。
- 引入 RemoteService / ExternalProcess backend。
- 增加 Plugin 性能指标、错误隔离和版本迁移。

### Platform Integration

- 提供 FFI / .NET 包装层。
- 支持库和插件打包。
- 支持 World 版本迁移。
- 支持批量实验、回放、报告和外部系统集成。

## Design Rules

- 核心术语只保留 `World / Entity / Component / Domain` 等 DUAN 现有概念。
- `.duan` 文件是模型权威源，编辑器和 CLI 都围绕它工作。
- CLI 必须能直接解析、校验和运行 `.duan` 文件，不能依赖生成 Rust。
- Library 和 Plugin 必须分开：库负责模型资产，Plugin 负责算法执行节点。
- Component 可以装配到 Entity。
- Entity / Domain 的逻辑用受控编排表达，不写通用代码。
- 复杂算法必须进入 Plugin。
- Plugin 底层只按接入方式分类，业务分类由用户元数据决定。
- Event / Reaction 是运行机制，不是建库主资产。
- 运行态 `World` 不承担编辑器半成品状态。
- 所有编排执行必须服从 DUAN 的 `Belief / Intent / Reality` 和 `World::step` 契约。
