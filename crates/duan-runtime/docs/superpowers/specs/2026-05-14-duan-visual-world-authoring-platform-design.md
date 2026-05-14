# DUAN Visual World Authoring Platform Design

## Position

DUAN 平台的目标是在现有 `World / Entity / Component / Domain / Event / Reaction` 运行时概念上，增加可视化建模和命令行执行能力。编辑器最终保存的产物必须是 CLI 能直接解析、校验和运行的模型文件，而不是生成出来的一段代码。

核心结论：

- `.duan` 文件是 Component / Entity / Domain / Plugin / World 的权威源。
- 编辑器直接读写 `.duan` 文件。
- `duan-cli` 直接解析 `.duan` 文件，校验后编译为 DUAN IR 并运行。
- Rust 是 DUAN runtime、CLI 和高性能插件的实现语言，不是可视化编辑的权威源。
- Library 和 Plugin 分包管理：库负责模型资产，插件负责算法执行。

## Goals

- 建立可复用的 Component / Entity / Domain 库。
- Component / Entity / Domain 都能通过结构化 `.duan` 文件定义和可视化编辑。
- Entity / Domain 的逻辑通过受控编排表达，支持输入、输出、条件、循环和插件调用。
- Plugin 定义算法节点的端口、参数、接入方式和部署文件，不定义底层业务分类。
- World 文件引用库资产和插件节点，配置实体实例、组件初值、启用 Domain、时间和输出。
- CLI 在没有可视化编辑器、没有生成 Rust 的情况下也能直接 validate / run。

## Non-Goals

- 不把 Scenario、Agent、Task、Sensor、Physics 等上层术语写进核心模型。
- 不把 Event / Reaction 做成库资产；事件仍由运行逻辑在需要的位置发出，Reaction 仍是运行机制。
- 不把 DUAN DSL 做成通用编程语言；复杂算法必须进入 Plugin。
- 不承诺第一阶段支持 Script、Builtin 或 Wasm backend。
- 不允许 Plugin 直接读写运行态 `World`、`Snapshot`、`CommandBuffer` 等内部结构。
- 不把编辑器的半成品状态塞进运行态 `World`。

## Architecture

```text
.duan source files
  ├── libraries: Component / Entity / Domain
  ├── plugins: Node schema + backend package
  └── worlds: runtime assembly
        |
        v
duan-cli parse / validate
        |
        v
DUAN IR
        |
        v
Runner
        |
        v
runtime World
```

分层职责：

- DSL Source：用户和编辑器共同维护的权威源。
- Parser / Validator：解析语法、引用、类型、权限、编排和插件端口。
- DUAN IR：强类型内部表示，不作为用户手写格式。
- Runner：从 IR 构建运行态 `World` 并执行 `World::step`。
- Plugin Executor：按端口契约调用算法实现。

## Core Concepts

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

Library 是模型资产集合，只包含 DUAN 已有建模概念：

```text
Library
├── ComponentDef
├── EntityDef
└── DomainDef
```

Library 回答“有什么可以建模”：

- 有哪些组件定义。
- 有哪些实体定义。
- 有哪些域定义。
- Entity 由哪些 Component 装配。
- Domain 读写哪些 Component。
- Entity / Domain 逻辑依赖哪些 Plugin 节点。

Library 可以声明 Plugin 依赖，也可以在 Entity / Domain 编排中引用 Plugin 节点，但 Library 不包含插件实现文件。Library 本身不是 Plugin。

### Plugin

Plugin 是算法执行包，解决“输入 -> 计算 -> 输出”：

```text
PluginPackage
├── plugin.duan
├── bin/
├── resources/
└── README.md
```

Plugin 只按接入方式分类，不按“运动、决策、校验、转换、探测”等业务语义分类。业务分类、标签、目录和图标都属于用户元数据，平台只存储并展示，不解释其语义。

## Plugin Backends

### Current Backends

第一阶段只把当前设计上能落地的接入方式写成正式能力：

- NativeLibrary：本地动态库，按 target 提供 `.dll`、`.so` 或 `.dylib`，通过固定 ABI 注册节点。
- ExternalProcess：独立进程，按 target 提供可执行文件，通过标准输入输出、socket 或约定协议通信。
- RemoteService：远程服务，插件文件只声明 endpoint、schema、超时、认证引用和错误策略。

三类 backend 都必须暴露相同的节点端口契约。Entity / Domain 编排只依赖节点 id、输入、输出和参数，不依赖 backend 类型。

### Future Backends

以下 backend 只作为未来扩展，不写入第一阶段承诺：

- Script：需要先选择脚本运行时，并设计沙箱、类型映射、错误模型和调用桥。
- Builtin：需要先建立 DUAN runtime 内置节点注册表、NodeDef schema 和端口契约，不能把普通内部函数直接算作 Builtin plugin。
- Wasm：WebAssembly 模块，适合沙箱化和跨平台算法节点，但需要 Wasm runtime、宿主 API、类型桥和调试方案。

## Package Layout

普通 DUAN 工程建议采用以下结构：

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
│       └── domains/
│           └── movement.duan
├── plugins/
│   └── base-math/
│       ├── plugin.duan
│       ├── bin/
│       │   ├── windows-x64/
│       │   │   └── duan_plugin_base_math.dll
│       │   ├── linux-x64/
│       │   │   └── libduan_plugin_base_math.so
│       │   └── macos-arm64/
│       │       └── libduan_plugin_base_math.dylib
│       ├── resources/
│       └── README.md
├── worlds/
│   └── demo.world.duan
├── runs/
│   └── .gitkeep
└── README.md
```

目录职责：

- `duan.toml`：工程入口，统一索引库、插件、默认 World 和输出目录。
- `libraries/`：模型资产库，只放 Component / Entity / Domain。
- `plugins/`：算法插件包，包含节点定义、动态库、外部进程、资源和部署说明。
- `worlds/`：可运行 World 文件，保存实体实例、组件初值、启用 Domain、时间和输出。
- `runs/`：CLI 运行输出，包括日志、快照、事件和指标。

目录边界：

- 不把动态库放进库目录。
- 不把 Component / Entity / Domain 放进插件目录。
- 库通过插件节点 id 引用算法，不关心插件来自 NativeLibrary、ExternalProcess 还是 RemoteService。

## Project File

`duan.toml` 只做工程入口，不表达模型逻辑：

```toml
[project]
id = "my-simulation"
name = "My Simulation"

[libraries]
base = "libraries/base/library.duan"

[plugins]
base_math = "plugins/base-math/plugin.duan"

[defaults]
world = "worlds/demo.world.duan"
output_dir = "runs"
```

CLI 默认从当前目录向上查找 `duan.toml`。用户也可以显式传入 `--project <path>`。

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

## Source Files

### Library File

`library.duan` 描述库元数据、资产入口和插件依赖：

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

  requires {
    plugin "base.math" version="0.1.0"
  }
}
```

库文件不隐式扫描目录，所有入口显式声明，方便校验、迁移和打包。`requires` 只声明依赖，不把插件包纳入库目录。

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

`plugin.duan` 描述算法节点、端口、参数、接入方式和平台产物。

NativeLibrary 示例：

```duan
plugin "base.math" version="0.1.0" name="Math Nodes" {
  backend NativeLibrary {
    target "windows-x64" path="bin/windows-x64/duan_plugin_base_math.dll" entry="duan_plugin_register"
    target "linux-x64" path="bin/linux-x64/libduan_plugin_base_math.so" entry="duan_plugin_register"
    target "macos-arm64" path="bin/macos-arm64/libduan_plugin_base_math.dylib" entry="duan_plugin_register"
  }

  node "base.integrate_motion" name="Integrate Motion" mode=PerEntity {
    input "position" type=record("base.Position")
    input "velocity" type=record("base.Velocity")
    input "dt" type=f64
    output "next_position" type=record("base.Position")
  }
}
```

ExternalProcess 示例：

```duan
plugin "base.optimizer" version="0.1.0" name="Optimizer Nodes" {
  backend ExternalProcess {
    target "windows-x64" path="bin/windows-x64/optimizer.exe" protocol="jsonl"
    target "linux-x64" path="bin/linux-x64/optimizer" protocol="jsonl"
  }

  node "base.optimize_route" name="Optimize Route" mode=Batch {
    input "requests" type=array(record("base.RouteRequest"))
    output "routes" type=array(record("base.RouteResult"))
  }
}
```

RemoteService 示例：

```duan
plugin "base.remote_ai" version="0.1.0" name="Remote AI Nodes" {
  backend RemoteService {
    endpoint env="DUAN_REMOTE_AI_ENDPOINT"
    timeout_ms 3000
    auth env="DUAN_REMOTE_AI_TOKEN"
  }

  node "base.predict_action" name="Predict Action" mode=Single {
    input "state" type=record("base.AgentState")
    output "intent" type=record("base.MoveIntent")
  }
}
```

规则：

- Plugin 包独立于 Library 包。
- Plugin 不定义业务纵向分类。
- `metadata` 可以包含 category、tags、icon、group，但底层不解释它们。
- Plugin 节点只能通过输入输出端口交换数据。
- NativeLibrary backend 必须按 target 声明二进制路径和入口函数。
- ExternalProcess backend 必须声明可执行文件、通信协议、超时和错误策略。
- RemoteService backend 必须声明 endpoint、schema、超时、认证引用和错误策略。
- Plugin 执行失败必须返回结构化错误，不能破坏 Runner。

### World File

World 文件描述一次可运行装配：

```duan
world "demo" name="Demo World" {
  use library="base"
  use plugin="base.math"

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
- World 文件显式声明本次运行使用的库和插件，便于复现。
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
duan inspect plugin base.math
duan inspect world worlds/demo.world.duan
duan format
duan format worlds/demo.world.duan
```

最小运行流程：

```text
read duan.toml
load library.duan
load component/entity/domain files
load plugin.duan and resolve backend artifact for current target
load world.duan
parse to AST
validate references, types, permissions, orchestration, plugin ports
compile to DUAN IR
load plugin executors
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
├── PluginBackendPlan
├── WorldConfig
├── LogicPlan
└── RuntimePlan
```

职责：

- 消除文本语法细节。
- 解析所有引用。
- 固化类型、端口和权限。
- 将 Entity tick 和 Domain compute 编译为可解释执行计划。
- 将 Plugin backend 编译为当前 target 的加载计划。
- 为错误定位保留 source span，能回到文件、行列、节点和端口。

IR 可以被解释执行，也可以在后续阶段作为代码生成、缓存和打包的基础。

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
- 库声明的 Plugin 依赖可解析。
- Entity / Domain 引用的 Plugin 节点存在且端口 schema 完整。

### Plugin Validation

- `plugin.duan` schema 完整。
- Plugin id、node id 在工程内唯一。
- 输入输出端口类型可解析。
- 当前 backend 是第一阶段支持的类型，或被明确标记为 future/disabled。
- NativeLibrary backend 对当前 target 有可用 artifact。
- NativeLibrary entry 符合 DUAN 插件 ABI。
- ExternalProcess backend 的入口、协议、权限和错误策略完整。
- RemoteService backend 的 endpoint、schema、超时、认证引用和错误策略完整。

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

- 依赖库和插件可解析。
- Entity 实例引用合法 EntityDef。
- Component 实例满足 EntityDef 装配规则。
- Component 值符合字段 schema。
- Domain 实例参数合法。
- Domain 调度依赖无环。
- World 文件版本可迁移。
- 当前 target 能加载 World 所需 Plugin backend。

## Editor

编辑器直接读写 `.duan` 文件，并围绕模型、插件和 World 编辑器展开：

- Component Editor：字段、类型、默认值、单位、约束、显示信息。
- Entity Editor：Component 装配、参数、tick 编排。
- Domain Editor：reads / writes / after、参数、compute 编排。
- Plugin Editor：节点端口、参数 schema、backend、target artifact、元数据。
- World Editor：Entity 实例、Component 初值、Domain 启用、库和插件选择、时间和输出。

通用交互：

- 左侧资产库：Component / Entity / Domain / Plugin Node。
- 中间编辑区：结构表单、图编排画布、插件配置或 World 装配视图。
- 右侧属性面板：字段值、参数、端口 schema、错误策略。
- 底部诊断区：校验错误、运行日志、事件和性能指标。

编辑器不直接操作运行态 `World`。运行预览通过 CLI / Runner 创建独立运行实例。

## Tooling

DUAN DSL 必须配套工具，否则用户不可用：

- `duan format`：稳定格式化 `.duan` 文件。
- `duan validate`：命令行校验。
- `duan inspect`：查看库、插件、World、节点和 IR 摘要。
- `duan plugin check`：检查当前 target 的插件 artifact、backend 配置、ABI 或通信协议。
- 语法高亮：VS Code / 编辑器插件。
- 诊断协议：文件、行列、对象路径、错误码、修复建议。
- 版本迁移：`duan migrate` 将旧 schema 升级到新 schema。

第一阶段至少需要 formatter、parser、validator、inspect、plugin check 和 run。

## Phasing

### Foundation

- 定义 DUAN DSL 语法、AST、source span 和 formatter。
- 定义 DUAN 类型系统和表达式子集。
- 定义 Component / Entity / Domain / Plugin / World schema。
- 实现 parser、syntax validator 和 `duan format`。

### Execution Core

- 实现 AST 到 DUAN IR 的编译。
- 实现 Entity tick 和 Domain compute 的解释执行。
- 支持 `duan validate`、`duan run`、`duan step`。

### Plugin Packaging

- 支持工程级 `plugins/` 包结构。
- 支持 NativeLibrary backend 的 target artifact 解析。
- 定义 DUAN 插件 ABI 和 `duan_plugin_register` 入口。
- 实现 `duan plugin check`。

### Plugin Integration

- 支持 ExternalProcess backend。
- 支持 RemoteService backend。
- 增加 Plugin 性能指标、错误隔离和版本迁移。

### Visual Authoring

- 建立 Component / Entity / Domain / Plugin / World 编辑器。
- 支持拖拽 Entity、挂载 Component、启用 Domain、选择 Plugin、属性面板和实时校验。
- 支持 Entity / Domain 编排图编辑，并保存回 `.duan`。
- 支持运行预览和快照查看。

### Future Extension

- 评估 Script backend。
- 评估 Builtin backend。
- 评估 Wasm backend。
- 支持插件包安装、升级和目标平台过滤。
- 支持库、插件和 World 打包。
- 支持 World 版本迁移、批量实验、回放、报告和外部系统集成。

## Design Rules

- 核心术语只保留 `World / Entity / Component / Domain` 等 DUAN 现有概念。
- `.duan` 文件是模型权威源，编辑器和 CLI 都围绕它工作。
- CLI 必须能直接解析、校验和运行 `.duan` 文件，不能依赖生成 Rust。
- Library 和 Plugin 必须分开：库负责模型资产，Plugin 负责算法执行节点。
- Plugin 包统一放在工程级 `plugins/`，动态库放在插件包的 `bin/<target>/` 下。
- 当前正式 backend 只包括 NativeLibrary、ExternalProcess、RemoteService。
- Script、Builtin、Wasm 只能作为未来扩展，不作为当前承诺。
- Component 可以装配到 Entity。
- Entity / Domain 的逻辑用受控编排表达，不写通用代码。
- 复杂算法必须进入 Plugin。
- Plugin 底层只按接入方式分类，业务分类由用户元数据决定。
- Event / Reaction 是运行机制，不是建库主资产。
- 运行态 `World` 不承担编辑器半成品状态。
- 所有编排执行必须服从 DUAN 的 `Belief / Intent / Reality` 和 `World::step` 契约。
