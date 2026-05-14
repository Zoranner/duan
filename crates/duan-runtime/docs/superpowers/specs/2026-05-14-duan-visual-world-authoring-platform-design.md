# DUAN Visual World Authoring Platform Design

## Context

DUAN 当前核心已经稳定在 `World / Entity / Component / Domain / Event / Reaction` 这组运行时概念上，并通过 `Belief / Intent / Reality` 区分实体意图表达与域事实裁定。未来平台目标不是再增加一套“场景”“代理”或行业模型术语，而是在这些已有概念之上提供可视化建模能力：用户能够建立库、编辑 Component、装配 Entity、编辑 Domain、通过拖拽连线编排逻辑和算法，最终搭出一个可运行的 `World`。

本设计吸收旧规划中的可视化建模、插件接入、命令行验证、跨语言包装等方向，但重新收敛术语边界：

- `World` 是唯一运行对象；产品界面可以叫“场景”，但核心设计不新增 Scenario 概念。
- 库不是插件。库负责模型资产，插件负责输入-计算-输出的算法执行。
- 编排是可视化编辑能力：用户看到节点、端口、连线、条件和循环，但第一阶段不把这些结构作为手写源格式。
- Event / Reaction 仍是运行时机制，不作为用户建库时的主资产。

## Goal

建立一套面向可视化编辑的 DUAN 平台架构，使后续能够支持：

- 建立可复用的 Component / Entity / Domain 库。
- 在编辑 Component、Entity、Domain、World 时都预留拖拽连线表达数据流与逻辑的能力。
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

### Visual Orchestration

可视化编排是编辑器层能力，不是 DUAN 的新增核心术语，也不是第一阶段的手写文件格式。用户在界面上看到的是节点、端口、连线、条件、循环和分组；平台内部可以把它转换成生成 Rust、受控 IR 或运行 adapter。

底层只保留稳定的结构语义：

- Source：从当前上下文读取数据。
- PluginCall：调用插件暴露的输入输出节点。
- Sink：将结果写回当前上下文允许的位置。
- Constant / Parameter：常量和参数入口。
- Branch：根据 bool 输入选择 true / false 出口。
- Switch：根据枚举、字符串或整数选择出口。
- Loop：有边界的循环结构，例如遍历集合、带最大次数的 while 或 repeat。
- Merge / Sequence / Group：合并分支、顺序组织和复合节点。

这些结构用于解释可视化编辑能力和未来生成目标，不要求用户手写。业务节点类型不进入底层。一个 `PluginCall` 可以在用户分类中叫“积分算法”“策略选择”“指标计算”，但平台只关心输入端口、输出端口、参数 schema 和接入方式。

第一阶段落地时，Component / Entity / Domain 逻辑用 Rust 表达；World 装配用 `*.world.toml` 表达。未来可视化编排如果生成 IR，也必须满足：

- 所有可执行入口明确。
- 数据传递和执行顺序明确。
- 条件与循环边界可验证。
- 同一输入下执行顺序可复现。
- 写回位置不能越过 Component / Entity / Domain / World 的权限边界。

### World Config

可编辑 World 配置是运行态 `World` 的保存形态，不是新的核心对象。它保存：

- World 元数据。
- 依赖的 Library。
- Entity 实例及其 Component 初始值。
- 启用的 Domain 实例及参数。
- 时间、输出、运行入口和编辑器布局。
- 版本信息与迁移记录。

World 配置不保存运行态 `Snapshot`、`EventBuffer`、`CommandBuffer`、调度缓存、dirty 标记，也不保存算法逻辑。

## Authoring Levels

### Component Authoring

编辑 Component 时，用户定义字段、类型、默认值、单位、显示信息、约束和派生逻辑。第一阶段这些内容由 Rust struct、宏属性、trait impl 和普通函数表达，catalog 负责导出给编辑器。

Component 可视化编辑未来需要覆盖：

- 字段默认值。
- 字段派生和显示值。
- 单位换算。
- 字段约束和校验。
- 数据归一化。

权限约束：

- 只能读写本组件实例字段。
- 不能访问 World。
- 不能跨实体读取。
- 不能裁定 `Reality`。

第一阶段 Rust 示例：

```rust
#[derive(Clone, Default, DuanComponent)]
#[duan(id = "base.Velocity", kind = Reality, name = "Velocity")]
pub struct Velocity {
    #[duan(unit = "m/s", default = 0.0)]
    pub x: f64,
    #[duan(unit = "m/s", default = 0.0)]
    pub y: f64,
}

impl Velocity {
    pub fn speed(&self) -> f64 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
}
```

### Entity Authoring

编辑 Entity 时，用户装配 Component，并定义实体行为。实体行为表达“这个实体如何更新自身认知和意图”。第一阶段实体行为由 Rust `Entity::tick` 承载。

Entity 定义包含：

- 必需 Component。
- 可选 Component。
- 默认 Component 值。
- Entity 参数。
- Entity tick 实现。

Entity 行为的职责：

- 组件默认值联动。
- 实体级校验。
- 实体参数映射。
- 读取自身组件和允许的快照输入。
- 产生自身 `Belief / Intent`。
- 表达条件判断、状态机、循环遍历和提前退出等实体内部行为。

权限约束：

- 可以读取自身组件。
- 可以读取执行契约允许的 Snapshot 数据。
- 只能写自身 `Belief / Intent`。
- 不能直接写 `Reality`。
- 不能直接 spawn / destroy，除非通过 DUAN 运行时允许的命令路径表达。

第一阶段 Rust 示例：

```rust
impl Entity for MovingObject {
    fn tick(ctx: &mut EntityContext) {
        if ctx.read::<Health>().is_some_and(|health| health.value <= 0.0) {
            return;
        }

        for target in ctx.nearby_targets() {
            if target.is_reachable() {
                ctx.intent(MoveIntent::towards(target.position));
                break;
            }
        }
    }
}
```

未来可视化实体编排可以把这类条件和循环显示为拖拽连线，但保存时应生成 Rust 或受控 IR，而不是让用户维护边表。

### Domain Authoring

编辑 Domain 时，用户定义域的读写边界，并定义事实裁定逻辑。Domain 逻辑表达“根据输入和算法如何裁定 Reality”。第一阶段由 Rust `Domain` 实现承载。

Domain 定义包含：

- `reads` Component 集合。
- `writes` Component 集合。
- 参数 schema。
- `after` 依赖。
- Domain compute 实现。

Domain 逻辑的职责：

- 选择参与计算的实体集合。
- 从 Snapshot / Intent / Runtime / Parameter 读取输入。
- 调用插件节点。
- 根据条件选择不同算法路径。
- 在受控循环中遍历候选集合或批处理结果。
- 合并输出。
- 写回授权的 `Reality`。
- 必要时发出运行时 Event。

权限约束：

- 输入来源必须落在 `reads` 或运行时上下文中。
- 输出写回必须落在 `writes` 中。
- 不能写其他 Domain 负责的 `Reality`。
- 插件不能绕过 Domain 直接访问 World。

第一阶段 Rust 示例：

```rust
impl Domain for MovementDomain {
    type Reads = duan::component_set!(Position, Velocity);
    type Writes = duan::component_set!(Position);
    type After = duan::domain_set!();

    fn compute(&mut self, ctx: &mut DomainContext<Self>, dt: f64) {
        for entity in ctx.query::<(Position, Velocity)>() {
            let next = integrate_motion(entity.position, entity.velocity, dt);

            if self.can_move(entity.id, next) {
                ctx.write(entity.id, next);
            } else {
                ctx.write(entity.id, self.clamp_position(next));
            }
        }
    }
}
```

未来可视化 Domain 编排可以把选择实体集合、条件分支、循环和插件调用显示出来，但仍必须由生成 adapter 通过 `DomainContext` 写回授权 `Reality`。

### World Authoring

编辑 World 时，用户创建 Entity 实例、配置 Component 初始值、启用 Domain、设置运行参数和输出。第一阶段 World 编辑就是编辑 `*.world.toml`，不在 World 文件里保存算法逻辑。

World 配置的职责：

- 创建和组织 Entity 实例。
- 配置 Domain 实例。
- 绑定全局参数。
- 配置输出、日志、回放和批量运行。
- 组织编辑器视图中的空间布局、关系图和分组。

权限约束：

- World 配置是装配层，不直接改写运行帧内事实。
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

调用上下文决定错误策略：

- Component 逻辑：标记字段校验失败。
- Entity 逻辑：跳过本实体 tick 或写入默认 Intent。
- Domain 逻辑：失败当前 World、跳过实体、使用上一值或发出 Event。
- World 装配：停止构建、跳过初始化步骤或记录诊断。

## Validation

验证系统是平台核心能力，应由 CLI、Editor、Runner 共用。

### Library Validation

- Component 字段类型、默认值、单位和约束合法。
- Entity 必需组件存在。
- Entity 可选组件引用合法。
- Domain reads / writes 引用合法 Component。
- Domain writes 不在同一运行组合中冲突。
- 引用的插件节点存在。
- 插件节点端口类型可被 Rust 调用或未来可视化编排使用。

### Plugin Validation

- 插件包可加载。
- NodeDef 唯一且 schema 完整。
- 输入输出端口类型可序列化。
- backend 能力支持声明的 execution mode。
- 版本与 World / Library 要求兼容。

### Logic Validation

第一阶段逻辑由 Rust 承载，验证重点放在编译期和 catalog：

- Rust library crate 能通过 Cargo 构建。
- derive / attribute macro 能导出完整 catalog。
- Entity 声明的必需 Component 与 `bundle` 一致。
- Domain `Reads / Writes / After` 能映射到 catalog 中的 Component / Domain。
- 插件节点输入、输出和参数类型可序列化，并能生成稳定 schema。
- 静态插件节点能被 Rust 代码直接调用。

未来引入可视化编排后，再增加针对节点、端口、连线、条件、循环边界和写回权限的图验证。图验证是编辑器和生成器能力，不是第一阶段手写源格式要求。

### World Validation

- 依赖库可解析；如果声明外部插件，插件也必须可解析。
- Entity 实例引用合法 EntityDef。
- Component 实例满足 EntityDef 装配规则。
- Component 值符合字段 schema。
- Domain 实例参数合法。
- Domain 调度依赖无环。
- World 文件版本可迁移。

验证结果必须定位到可操作对象：Rust 类型、宏属性、字段、实体实例、域实例、插件节点或 World 配置项。未来可视化编排错误再定位到节点、端口和连线。

## Rust-Hosted DSL and Project Layout

可视化编辑需要可保存的源文件，但不应该为 DUAN 重新发明一门完整语言。主路线改为借用 Rust：库、组件、实体、域、算法和 catalog 都由 Rust crate 定义，直接使用 rustfmt、rust-analyzer、Cargo、类型系统、测试和文档工具。World 文件只保存一次具体装配和参数，不保存算法逻辑。

### Format Choice

第一阶段采用 Rust-hosted DSL：

- Component / Entity / Domain / Plugin Node 由 Rust 类型、trait impl、attribute macro 和 catalog macro 定义。
- Catalog 由 Rust 代码导出，供 CLI 和未来编辑器读取。
- World 装配使用 `*.world.toml`，只描述实体实例、组件初值、启用域、参数和输出。
- Runner 内部仍可以把 catalog + WorldConfig 编译成图 IR，但 IR 是机器产物，不是用户手写格式。

这条路线避免自研 parser、formatter、LSP 和高亮系统。Rust 负责代码表达能力，TOML 负责轻量装配配置。

### Project Structure

假设本地已经安装 `duan-cli`，一个普通仿真工程建议采用以下结构：

```text
my-simulation/
├── duan.toml
├── Cargo.toml
├── libraries/
│   └── base/
│       ├── Cargo.toml
│       └── src/
│           ├── lib.rs
│           ├── components.rs
│           ├── entities.rs
│           ├── domains.rs
│           ├── plugins.rs
│           └── catalog.rs
├── worlds/
│   └── demo.world.toml
├── runs/
│   └── .gitkeep
├── tests/
│   └── demo_world.rs
└── README.md
```

目录职责：

- `duan.toml`：DUAN 工程入口，告诉 `duan-cli` 从哪里加载库和默认 World。
- 根 `Cargo.toml`：Rust workspace，管理本工程里的仿真库 crate。
- `libraries/`：用户自己的 DUAN 库，每个库是一个 Rust crate。
- `worlds/`：World 装配配置，只写实例、参数、输出，不写算法。
- `runs/`：CLI 运行输出，包括日志、快照、事件和指标。
- `tests/`：针对库和 World 装配的 Rust 测试。

如果后续需要外部插件，可以增加 `plugins/`，但第一阶段插件节点也可以先写在库 crate 里。

### Project File

`duan.toml` 是 CLI 入口：

```toml
[project]
id = "my-simulation"
name = "My Simulation"

[libraries]
base = "libraries/base"

[defaults]
world = "worlds/demo.world.toml"
output_dir = "runs"
```

根 `Cargo.toml` 使用标准 workspace：

```toml
[workspace]
members = [
  "libraries/base",
]
resolver = "2"
```

`duan-cli` 可以通过 `duan.toml` 找到库路径，通过 Cargo 构建或加载库 catalog，再读取 World 配置运行。

### Library Crate

一个库就是一个 Rust crate。`libraries/base/src/lib.rs` 只组织模块和导出 catalog 注册函数：

```rust
pub mod catalog;
pub mod components;
pub mod domains;
pub mod entities;
pub mod plugins;

pub use catalog::register;
```

库 crate 的职责：

- 定义 Component Rust 类型。
- 定义 Entity Rust 类型和 `Entity` 实现。
- 定义 Domain Rust 类型和 `Domain` 实现。
- 定义可复用插件节点或算法函数。
- 导出 catalog，让 CLI / Editor 知道有哪些可用资产、字段、参数和构造器。

### Component Definition

Component 用 Rust struct 定义，并通过宏导出编辑器元数据：

```rust
#[derive(Clone, Default, DuanComponent)]
#[duan(id = "base.Position", kind = Reality, name = "Position")]
pub struct Position {
    #[duan(unit = "m", default = 0.0)]
    pub x: f64,
    #[duan(unit = "m", default = 0.0)]
    pub y: f64,
}
```

宏负责生成或注册：

- Component id。
- `Belief / Intent / Reality` 种类。
- 字段名称、类型、默认值、单位和显示元数据。
- 组件值的序列化 / 反序列化入口。

组件内部派生值、校验和格式化优先用 Rust 函数或 trait 实现，不在第一阶段要求图形化表达。

### Entity Definition

Entity 用 Rust 类型实现 DUAN 的 `Entity` trait，并通过元数据声明组件装配：

```rust
#[derive(DuanEntity)]
#[duan(id = "base.MovingObject", name = "Moving Object")]
#[duan(require(Position, Velocity))]
pub struct MovingObject;

impl Entity for MovingObject {
    fn bundle() -> impl ComponentBundle + Send + 'static {
        (Position::default(), Velocity::default())
    }

    fn tick(ctx: &mut EntityContext) {
        // Entity 逻辑用 Rust 写，输出仍受 DUAN 契约约束。
    }
}
```

Entity 的逻辑判断、循环、状态机和策略先用 Rust 表达。未来如果要可视化编辑 Entity 行为，可以由编辑器生成 Rust 或生成内部 IR，但用户源格式不直接写边表。

### Domain Definition

Domain 用 Rust 实现，继续以 `Reads / Writes / After` 作为事实裁定边界：

```rust
#[derive(DuanDomain)]
#[duan(id = "base.MovementDomain", name = "Movement Domain")]
pub struct MovementDomain {
    #[duan(default = 10.0)]
    pub max_step: f64,
}

impl Domain for MovementDomain {
    type Reads = duan::component_set!(Position, Velocity);
    type Writes = duan::component_set!(Position);
    type After = duan::domain_set!();

    fn compute(&mut self, ctx: &mut DomainContext<Self>, dt: f64) {
        // Domain 算法用 Rust 写，写入仍只能落在 Writes 声明内。
    }
}
```

条件、循环、分支和批处理全部先使用 Rust。Catalog 只暴露 Domain 读写边界、参数 schema、默认值和构造器。

### Plugin Node Definition

插件解决输入-计算-输出。第一阶段不强制动态插件，先允许库 crate 内定义静态节点：

```rust
#[derive(DuanNode)]
#[duan(id = "base.integrate_motion", name = "Integrate Motion")]
pub struct IntegrateMotion;

impl AlgorithmNode for IntegrateMotion {
    type Input = MotionInput;
    type Output = MotionOutput;
    type Params = MotionParams;

    fn execute(input: Self::Input, params: &Self::Params) -> Self::Output {
        // pure calculation
    }
}
```

底层仍只按接入方式区分插件 backend。业务分类、标签和目录由用户元数据决定。动态库、脚本和远程服务可以在后续阶段接入，但不影响第一阶段的 Rust-hosted 设计。

### Catalog Registration

`catalog.rs` 把库资产注册给平台：

```rust
pub fn register(registry: &mut duan_catalog::Registry) {
    registry.component::<Position>();
    registry.component::<Velocity>();
    registry.entity::<MovingObject>();
    registry.domain::<MovementDomain>();
    registry.node::<IntegrateMotion>();
}
```

`duan-cli inspect library base` 应能输出 catalog JSON，供编辑器和调试使用：

```json
{
  "components": ["base.Position", "base.Velocity"],
  "entities": ["base.MovingObject"],
  "domains": ["base.MovementDomain"],
  "nodes": ["base.integrate_motion"]
}
```

Catalog 是编辑器的资产来源；Rust 源码是库的真实定义来源。

### World Config

World 文件只保存装配，不保存算法逻辑。建议第一阶段使用 TOML：

```toml
[world]
id = "demo"
name = "Demo World"

[time]
delta_time = 0.016
duration = 10.0

[[entities]]
id = "object_001"
def = "base.MovingObject"

[entities.components."base.Position"]
x = 0.0
y = 0.0

[entities.components."base.Velocity"]
x = 1.0
y = 0.0

[[domains]]
def = "base.MovementDomain"

[domains.params]
max_step = 10.0

[outputs]
snapshots = "runs/demo/snapshots.jsonl"
events = "runs/demo/events.jsonl"
logs = "runs/demo/run.log"
```

World config 的职责：

- 引用 EntityDef 创建实例。
- 填写 Component 初始值。
- 启用 Domain 并填写参数。
- 设置时间和输出。

World config 不表达 `if`、`for`、算法调用或组件内部逻辑。这些属于 Rust 库或未来可视化图编辑器生成的实现。

### CLI Minimum Flow

第一阶段即使没有可视化编辑器，也应支持以下命令：

```text
duan validate
duan run
duan run worlds/demo.world.toml
duan inspect library base
duan catalog export base --output runs/base.catalog.json
```

最小运行流程：

```text
read duan.toml
build/load Rust library catalog through Cargo
load World TOML
validate World config against catalog
instantiate runtime World
run or step
write outputs under runs/
```

### File Format Rules

- Rust 源码是 Component / Entity / Domain / Plugin Node 的权威定义。
- `duan.toml` 是工程入口。
- `*.world.toml` 只保存 World 装配和参数。
- Catalog JSON 是导出产物，不作为手写源文件。
- 运行输出必须进入 `runs/`。
- 编辑器未来可以编辑 `*.world.toml`，也可以生成 Rust 库代码；但不能另存一套绕过 Rust/catalog 的模型真相源。

## Runner

Runner 负责从 `duan.toml`、Rust library catalog 和 `*.world.toml` 构建运行态 `World`：

```text
load duan.toml
build/load Rust library crates
collect exported catalog
load World TOML
validate
instantiate Entity and Component bundles
instantiate Domain values
register required runtime handlers
build World
step / run / pause / resume
collect snapshots / events / logs / metrics
```

Runner 不应让插件直接访问运行态 `World`。第一阶段 Domain 算法直接由 Rust `Domain` 实现承载，Runner 只负责参数反序列化、实例化和调度。后续如果引入可视化图或插件节点，仍必须由生成的 Rust adapter 或受控 IR adapter 通过 `DomainContext` 写回授权 Reality。

Entity 逻辑同理：第一阶段使用 Rust `Entity::tick`。后续可视化行为编辑可以生成 Rust 或生成受控 IR，但不能绕过 `Belief / Intent / Reality` 边界。

## Editor

编辑器围绕 catalog 和 World 装配展开。第一阶段它不需要直接编辑算法图，而是消费 Rust 库导出的资产：

- Library Browser：展示 Rust catalog 中的 Component / Entity / Domain / Plugin Node。
- World Editor：创建 Entity 实例、填写 Component 初值、启用 Domain、配置参数和输出。
- Run Panel：执行 validate / run / step，展示快照、日志、事件和指标。
- Catalog Inspector：查看字段、读写边界、参数 schema、文档注释和来源 Rust 类型。

通用交互：

- 左侧资产库：从 catalog 读取 Component / Entity / Domain。
- 中间 World 编辑区：实体实例列表、空间/关系视图、Domain 启用列表。
- 右侧属性面板：组件字段值、Domain 参数、输出配置。
- 底部诊断区：校验错误、运行日志、事件、性能指标。

编辑器只编辑 `*.world.toml` 和未来可能生成的 Rust 源码，不直接操作运行态 `World`。运行预览通过 Runner 创建独立运行实例。

可视化逻辑编排是后续能力：它可以基于 catalog 和插件节点生成 Rust 代码或受控 IR，但不应把复杂边表作为用户手写格式。

## CLI and FFI

CLI 应作为最早可落地的非 UI 入口：

```text
duan validate
duan run
duan run worlds/demo.world.toml
duan step worlds/demo.world.toml --steps 1
duan inspect library base
duan catalog export base --output runs/base.catalog.json
```

FFI / .NET 包装层只暴露稳定数据边界：

- 加载 Rust 库 catalog。
- 加载插件节点 catalog。
- 验证 World 文件。
- 构建运行实例。
- step / run / pause / resume。
- 获取快照、事件、日志和诊断。

FFI 不直接暴露 Rust 泛型、`DomainContext`、`Snapshot` 内部结构或插件内部指针。

## Phasing

### Foundation

- 定义 Rust catalog 数据结构：`ComponentDef / EntityDef / DomainDef / NodeDef`。
- 定义 derive / attribute / catalog macro。
- 定义 `duan.toml` 和 `*.world.toml` schema。
- 实现 catalog export 和只读 validator。

### Static Execution

- 支持 Rust library crate 注册 Component / Entity / Domain。
- 支持 Static backend 节点注册。
- 支持 World TOML 构建运行态 `World`。
- 提供 CLI validate / run。

### Visual Authoring

- 建立基于 catalog 的 Library Browser 和 World Editor。
- 支持拖拽 Entity、挂载 Component、启用 Domain、属性面板和实时校验。
- 支持运行预览和快照查看。
- 后续再支持图形化逻辑编辑，并以生成 Rust 或受控 IR 的方式接入。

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
- 第一阶段借用 Rust 表达 Component / Entity / Domain 逻辑，不自研主 DSL。
- World 配置只保存装配和参数，不保存算法逻辑。
- 未来可视化编排可以生成 Rust 或受控 IR，但不能成为第二套模型真相源。
- Event / Reaction 是运行机制，不是建库主资产。
- 运行态 `World` 不承担编辑器半成品状态。
- 所有外层装配和未来图执行都必须服从 DUAN 的 `Belief / Intent / Reality` 和 `World::step` 契约。
