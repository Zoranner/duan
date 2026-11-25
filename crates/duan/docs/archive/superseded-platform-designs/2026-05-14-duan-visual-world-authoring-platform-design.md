# DUAN Visual World Authoring Platform Design

## Position

DUAN 平台的目标不是发明一门仿真 DSL，也不是把真实业务逻辑塞进可视化节点图，而是在现有 `World / Entity / Component / Domain / Event / Reaction` 运行时契约上，建立一套面向高性能仿真的包复用、场景装配、编辑器配置和交付机制。

核心结论：

- Rust package 是仿真能力的权威源，负责定义 Component、Entity、Domain、Event、Reaction 和真实运行逻辑。
- Scenario manifest 是场景装配的权威源，负责描述使用哪些包、启用哪些域、创建哪些实体、组件初值、运行参数和输出配置。
- Editor 不编辑业务逻辑，只编辑包暴露的 schema、实体实例、组件参数、场景布局、实验批次和观测视图。
- CLI / Editor 可以按项目依赖生成专用 Rust runner，并通过 `cargo build --release` 得到静态链接的高性能运行器。
- 客户交付默认使用预编译 runner + scenario + assets，不要求客户拿到源码或现场构建。

## Goals

- 支持 Component / Entity / Domain / Event / Reaction 通过 Rust package 复用。
- 支持速度、位置、重力、碰撞、生命值、阵营、传感器等基础能力独立打包，并在多个场景复用。
- 支持编辑器安装包后读取 schema 和 metadata，立即获得表单、校验、资产面板和场景装配能力。
- 支持只改 scenario 参数时无需重新构建，直接复用已有 runner 运行。
- 支持新增或升级包后自动生成 runner 项目并静态构建，以获得最好的运行性能。
- 支持客户侧二进制交付，保护仿真逻辑源码。

## Non-Goals

- 不设计 DUAN DSL，不实现通用表达式语言、解释器或可视化编程语言。
- 不让 Scenario manifest 表达 `Entity::tick`、`Domain::compute`、`Reaction::react` 的内部算法。
- 不把 Native DLL ABI 作为最高性能主线；动态库只作为后续可选扩展。
- 不把 ExternalProcess 作为域或实体热路径执行方式。
- 不要求客户交付包包含 Rust 源码；源码包属于开发期和 SDK 模式。
- 不把编辑器的半成品状态写入运行态 `World`。

## Architecture

```text
Rust simulation packages
  ├── component schemas
  ├── entity/domain/reaction factories
  ├── editor metadata
  └── Rust implementation
        |
        v
Scenario manifest
  ├── package dependencies
  ├── domain/reaction installation
  ├── entity instances
  ├── component initial values
  ├── run configuration
  └── outputs / experiments
        |
        v
Generated runner crate
        |
        v
cargo build --release
        |
        v
Static runner binary
        |
        v
duan-core::World
```

分层职责：

- `duan-core`：保持当前高性能运行时，定义执行契约、调度、快照、事件和 `World::step`。
- Package：用 Rust 定义可复用能力，并导出 schema、factory 和编辑器 metadata。
- Scenario：声明一次仿真的装配和参数，不包含真实算法。
- Runner Generator：根据项目依赖生成很薄的 Rust runner crate。
- Runner Binary：静态链接所有需要的 package，执行 scenario。
- Editor：安装包、读取 schema、编辑 scenario、触发构建、运行和展示结果。

## Core Boundary

现有 `duan-core` 不需要推倒重构。它已经是 Rust-first、类型驱动、静态链接友好的运行时，应该继续保持热路径简单、泛型化和高性能。

保持不动的核心能力：

- `World::step` 的执行契约。
- `Belief / Intent / Reality` 三元语义。
- `Entity::tick`、`Domain::compute`、`Reaction::react` 的 Rust trait 逻辑入口。
- `Domain::Writes / Reads / After` 的类型集合声明。
- `WorldBuilder::domain / on / observe / apply` 的装配方式。
- 存储、快照、调度、事件和 command commit 的现有运行时边界。

需要补出的 package-facing 能力：

- Package Registry：把 Rust 类型注册成可被 scenario 引用的 package item。
- Component Schema：描述组件字段、默认值、单位、范围和编辑器 metadata。
- Component Decode：把 scenario 中的结构化值解码成具体 Rust 组件。
- Entity Factory：按 scenario 的 entity type 创建实体，并应用组件初值。
- Domain Factory：按 scenario 参数创建具体 Domain 实例。
- Reaction / Observer Factory：按 scenario 声明注册事件处理器。
- Fallible Build：提供 `try_build()` 或等价路径，让 CLI / Editor 得到结构化构建错误，而不是只能接收 panic。

这些能力应尽量放在 `duan-package`、`duan-scenario` 和 runner 装配层。`duan-core` 只暴露必要的小接口，不应变成字符串驱动 ECS，也不应把组件存储改成动态字段表。

## Repository Model

DUAN 平台不以 DSL 编译器为中心，而以 Rust 包生态和生成运行器为中心。

建议父仓库结构：

```text
duan-platform/
├── README.md
├── docs/
├── packages/
│   ├── duan-core/              # runtime crate
│   ├── duan-package/           # package registry/schema/factory API
│   ├── duan-scenario/          # manifest parser and validator
│   ├── duan-runner-generator/  # generated runner project writer
│   ├── duan-cli/               # build/run/inspect/package commands
│   └── duan-editor/            # optional visual editor
├── examples/
│   ├── free-fall/
│   └── naval-combat/
├── fixtures/
└── scripts/
```

父仓库可以用 workspace 管理平台源码开发，但对外分发不依赖单一 monorepo，也不要求用户手写本地 path dependency。真正的能力复用单位是 Cargo crate version、DUAN package id 和 package item id。

## Cargo Registry Distribution

DUAN package 分发基于私有 Cargo registry。这个 registry 负责 Rust crate 分发、版本管理、依赖解析、官方 crates 镜像和自有 crate 上传；DUAN 不再另造一套包下载服务。

分工：

- Cargo registry：解决 crate 如何发布、下载、镜像、校验和解析依赖。
- `duan-package.toml`：描述这个 crate 暴露哪些 DUAN package item。
- `schemas/`：提供编辑器无需编译即可读取的组件、实体、域、事件和反应器 schema。
- `package()` Rust 函数：在 generated runner 中注册真实运行能力。
- `Cargo.lock`：锁定项目实际使用的 crate 版本和 checksum。

包作者发布流程：

```text
write Rust crate
generate schemas
include duan-package.toml and schemas/ in crate package
cargo publish --registry duan-private
```

编辑器安装包时：

```text
resolve crate from private Cargo registry
download .crate package through Cargo or registry API
unpack metadata view
read duan-package.toml and schemas/
render editor UI
```

构建 runner 时，generated `Cargo.toml` 默认使用 registry dependency。开发模式下才通过 `[patch]` 或 workspace path override 指向本地源码。

## Package Model

Package 是 DUAN 能力复用的基本单位。每个 package 首先是一个可发布到私有 Cargo registry 的 Rust crate；同时包含 `duan-package.toml`、`schemas/` 和 Rust 注册入口。

一个 package 可以提供：

- Component 类型。
- Entity 类型和默认 bundle。
- Domain 类型和参数 factory。
- Event 类型。
- Reaction / Observer 类型。
- Editor metadata，例如字段显示名、单位、范围、分组、图标、默认值说明。
- 示例 scenario 和文档。

开发期包结构：

```text
duan-kinematics/
├── Cargo.toml
├── duan-package.toml
├── src/
│   ├── lib.rs
│   └── components.rs
├── schemas/
│   └── components.json
├── examples/
└── README.md
```

`Cargo.toml` 示例：

```toml
[package]
name = "duan-kinematics"
version = "0.1.0"
edition = "2024"
include = ["src/**", "duan-package.toml", "schemas/**", "README.md"]

[dependencies]
duan = { version = "0.1", registry = "duan-private" }
duan-package = { version = "0.1", registry = "duan-private" }
```

`duan-package.toml` 示例：

```toml
[duan.package]
id = "duan.kinematics"
version = "0.1.0"
name = "DUAN Kinematics Components"

[duan.rust]
crate = "duan-kinematics"

[provides.components]
"duan.kinematics.position-2" = "schemas/components/position-2.json"
"duan.kinematics.velocity-2" = "schemas/components/velocity-2.json"
```

Rust 注册入口示例：

```rust
pub fn package() -> duan_package::Package {
    duan_package::Package::new("duan.kinematics")
        .component::<Position2>("duan.kinematics.position-2")
        .component::<Velocity2>("duan.kinematics.velocity-2")
}
```

更完整的 package item 形态：

```rust
pub fn package() -> duan_package::Package {
    duan_package::Package::new("examples.free-fall.entities")
        .depends_on("duan.kinematics", "0.1")
        .depends_on("examples.free-fall.components", "0.1")
        .entity::<Ball>("examples.free-fall.entities.ball")
        .entity::<Ground>("examples.free-fall.entities.ground")
        .reaction::<GroundCollisionEvent, LogCollision>(
            "examples.free-fall.reactions.log-collision",
            |_| Ok(LogCollision),
        )
}
```

组件 schema trait 不应污染 `Component` 热路径，可以作为可选派生能力：

```rust
pub trait ScenarioComponent: duan::Component + Sized {
    fn schema() -> duan_package::ComponentSchema;
    fn decode(value: &duan_scenario::Value) -> duan_package::Result<Self>;
}
```

包之间组合时，类型身份以 package item id 和 Rust 类型共同决定。Package item id 使用小写点分段和 kebab 名称，例如 `duan.kinematics.position-2`、`examples.naval-combat.entities.ship`，不直接暴露 Rust 类型名。两个包不能各自声明一个同名 `duan.kinematics.position-2`；实体包和域包必须依赖同一个组件包，才能在生成 runner 后操作同一个 Rust 类型。

## Reusable Components and Domains

通用化发生在 Rust package 层，而不是 Scenario 或 DSL 层。

基础组件应该沉到稳定包：

- `duan.kinematics.position-2`
- `duan.kinematics.position-3`
- `duan.kinematics.velocity-2`
- `duan.kinematics.velocity-3`
- `duan.physics.mass`
- `duan.physics.collider-2`
- `duan.combat.health`
- `duan.identity.faction`

通用 Domain 依赖这些标准组件：

- `duan.physics.gravity` 读写 `duan.kinematics.position-2 / duan.kinematics.velocity-2`。
- `duan.physics.kinematics-2` 只做二维位置积分。
- `duan.combat.damage` 处理通用伤害结算。
- `duan.timing.cooldown` 处理通用冷却计时。

实体的复用通常弱于组件和域。`rigid-body-2`、`sensor-platform` 可以通用，`ball`、`ship`、`missile` 往往属于示例包或业务包。

## Scenario Manifest

Scenario manifest 只描述装配，不描述算法。推荐使用现成结构化格式，例如 TOML、YAML、JSON5 或 RON。文件扩展名可以按产品需要决定，但它不是 DSL。

自由落体示例：

```yaml
scenario:
  id: free_fall_demo
  package: examples.free-fall

packages:
  - id: duan.kinematics
    version: 0.1.0
  - id: examples.free-fall.components
    version: 0.1.0
  - id: examples.free-fall.domains
    version: 0.1.0
  - id: examples.free-fall.entities
    version: 0.1.0

domains:
  - type: examples.free-fall.domains.motion
    factory: earth

entities:
  - id: ground
    type: examples.free-fall.entities.ground
    components:
      duan.kinematics.position-2: { x: 0.0, y: 0.0 }
      examples.free-fall.components.static-body: {}
      examples.free-fall.components.collider: { restitution: 0.8 }

  - id: ball
    type: examples.free-fall.entities.ball
    components:
      duan.kinematics.position-2: { x: 0.0, y: 10.0 }
      duan.kinematics.velocity-2: { vx: 0.0, vy: 0.0 }

run:
  delta_time: 0.01
  max_time: 20.0

outputs:
  frames: runs/free_fall/frames.jsonl
  events: runs/free_fall/events.jsonl
  metrics: runs/free_fall/metrics.json
```

舰队对抗示例：

```yaml
scenario:
  id: naval_combat_demo
  package: examples.naval-combat

packages:
  - id: duan.kinematics
    version: 0.1.0
  - id: examples.naval-combat.components
    version: 0.1.0
  - id: examples.naval-combat.domains
    version: 0.1.0
  - id: examples.naval-combat.entities
    version: 0.1.0
  - id: examples.naval-combat.reactions
    version: 0.1.0

domains:
  - type: examples.naval-combat.domains.motion
  - type: examples.naval-combat.domains.combat
  - type: examples.naval-combat.domains.collision

reactions:
  - type: examples.naval-combat.reactions.on-fire
  - type: examples.naval-combat.reactions.on-hit
  - type: examples.naval-combat.reactions.on-missile-expired
  - type: examples.naval-combat.reactions.on-ship-destroyed

entities:
  - id: blue_01
    type: examples.naval-combat.entities.ship
    components:
      examples.naval-combat.components.faction: { team: 0 }
      duan.kinematics.position-2: { x: 80.0, y: 120.0 }
      duan.kinematics.velocity-2: { vx: 18.0, vy: 0.0 }
      examples.naval-combat.components.health: { current: 100.0, max: 100.0 }
      examples.naval-combat.components.radar: { range: 260.0 }
      examples.naval-combat.components.weapon:
        range: 180.0
        damage: 25.0
        missile_speed: 80.0
        fire_cooldown: 1.5

  - id: red_01
    type: examples.naval-combat.entities.ship
    components:
      examples.naval-combat.components.faction: { team: 1 }
      duan.kinematics.position-2: { x: 720.0, y: 360.0 }
      duan.kinematics.velocity-2: { vx: -16.0, vy: 0.0 }
      examples.naval-combat.components.health: { current: 100.0, max: 100.0 }
      examples.naval-combat.components.radar: { range: 260.0 }
      examples.naval-combat.components.weapon:
        range: 180.0
        damage: 25.0
        missile_speed: 80.0
        fire_cooldown: 1.5
```

Manifest 可以表达：

- 包依赖和版本。
- Domain / Reaction 安装顺序。
- Entity 实例和组件初值。
- Domain 参数。
- 运行步长、最大时间、停止条件。
- 输出路径、指标、实验批次。

Manifest 不表达：

- `Entity::tick` 如何决策。
- `Domain::compute` 如何裁定事实。
- `Reaction::react` 如何 spawn / destroy。
- 复杂搜索、规划、物理求解或外部模型调用。

## Scenario Assembly

生成 runner 后，scenario 装配发生在静态链接的 Rust 进程内。Registry 持有所有 package 注册项，scenario 只通过 item id 选择类型和参数。

装配流程：

```text
load scenario
resolve package items from registry
create WorldBuilder
install domains through DomainFactory
install reactions and observers through HandlerFactory
build World with try_build
spawn entities through EntityFactory
decode and apply component initial values
run step loop
```

Entity factory 需要支持两类组件：

- Entity 默认 bundle：来自 `Entity::bundle()`，适合实体固定需要的认知、意图或默认事实。
- Scenario override bundle：来自 scenario 的组件初值，用于位置、速度、阵营、参数化装备等可编辑配置。

推荐装配语义：

- 先创建实体并应用 `Entity::bundle()`。
- 再应用 scenario 中显式声明的组件值。
- 如果 scenario 覆盖了默认 bundle 中已有组件，以 scenario 为准。
- 如果 scenario 提供了实体不支持的组件，由 package schema 决定是允许扩展、警告还是报错。

Runner 侧示意：

```rust
let registry = duan_package::Registry::new()
    .install(duan_kinematics::package())
    .install(examples_free_fall_components::package())
    .install(examples_free_fall_domains::package())
    .install(examples_free_fall_entities::package());

let mut builder = duan::World::builder();

for domain in scenario.domains() {
    builder = registry.install_domain(builder, domain)?;
}

for reaction in scenario.reactions() {
    builder = registry.install_reaction(builder, reaction)?;
}

let mut world = builder.try_build()?;

for entity in scenario.entities() {
    registry.spawn_entity(&mut world, entity)?;
}
```

这里的动态性只存在于启动装配阶段。`World::step` 之后仍然运行静态链接的 Rust 逻辑，不走解释器、字符串查找或动态字段访问。

## Generated Runner

为了获得最高性能，DUAN 使用生成 runner 的方式把项目依赖静态链接成专用二进制。

生成目录示例：

```text
my-simulation/
├── scenario.yaml
├── assets/
├── runs/
└── .duan/
    └── build/
        └── runner/
            ├── .cargo/
            │   └── config.toml
            ├── Cargo.toml
            └── src/
                └── main.rs
```

生成的 `Cargo.toml`：

```toml
[package]
name = "duan-generated-runner"
version = "0.0.0"
edition = "2024"

[dependencies]
duan = { version = "0.1", registry = "duan-private" }
duan-package = { version = "0.1", registry = "duan-private" }
duan-scenario = { version = "0.1", registry = "duan-private" }
duan-kinematics = { version = "0.1.0", registry = "duan-private" }
examples-free-fall-components = { version = "0.1.0", registry = "duan-private" }
examples-free-fall-domains = { version = "0.1.0", registry = "duan-private" }
examples-free-fall-entities = { version = "0.1.0", registry = "duan-private" }
```

生成的 `.cargo/config.toml`：

```toml
[registries.duan-private]
index = "sparse+https://registry.example.com/api/v1/crates/"
```

生成的 `main.rs`：

```rust
fn main() -> duan::Result<()> {
    let scenario_path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "scenario.yaml".to_string());

    let scenario = duan_scenario::load(&scenario_path)?;

    let registry = duan_package::Registry::new()
        .install(duan_kinematics::package())
        .install(examples_free_fall_components::package())
        .install(examples_free_fall_domains::package())
        .install(examples_free_fall_entities::package());

    duan::Runner::new(registry).run(scenario)
}
```

构建规则：

- 只改组件初值、实体数量、domain 参数、运行参数和输出配置时，不重新构建。
- 新增、删除或升级 package 时，重新生成 runner 并执行 `cargo build --release`。
- runner 构建产物按 `Cargo.lock`、target triple、feature set 和 build profile 缓存。
- 构建失败必须回到 package id、crate name、crate version、registry 和生成 runner 文件。
- 本地源码调试通过 generated runner 的 `[patch]` 或 workspace path override 实现，不作为 scenario 的默认分发方式。

## Performance Strategy

性能优先级固定如下：

```text
Static Rust runner
  > Native dynamic package ABI
  > Wasm
  > External process
  > Interpreted graph / DSL
```

主线采用 Static Rust runner：

- 热路径是普通 Rust 调用。
- 允许编译器内联、单态化和跨 crate 优化。
- 可以继续使用 Criterion benchmark、profiling 和 release profile 调优。
- 不引入 FFI 边界、解释器调度或跨进程通信。

Native dynamic package ABI 可以作为后续扩展，但不能替代最高性能主线。若未来支持动态包，也必须要求批量读写 API，避免逐字段跨 ABI 调用。

## Editor

编辑器围绕 package schema 和 scenario manifest 工作。

编辑器职责：

- 安装和管理 package。
- 读取 Component / Entity / Domain / Reaction schema。
- 提供实体实例列表、场景画布、组件参数表单、domain 开关和 reaction 装配。
- 显示 Domain 依赖链和 read/write 边界，但不编辑内部算法。
- 触发 runner 生成、构建、运行和缓存复用。
- 展示事件时间线、日志、快照、指标和批量实验结果。

编辑器不做：

- 不编辑 `Entity::tick`、`Domain::compute` 或 `Reaction::react` 的算法。
- 不直接修改运行态 `World`。
- 不保存运行态 `Snapshot`、`EventBuffer`、`CommandBuffer`、调度缓存或 dirty 标记。
- 不把图节点当成业务逻辑的权威源。

## CLI

CLI 是编辑器之外的稳定入口。

命令建议：

```text
duan package inspect <package>
duan package install <package>
duan scenario validate scenario.yaml
duan runner generate scenario.yaml
duan runner build scenario.yaml --release
duan run scenario.yaml
duan run scenario.yaml --runner target/release/duan-generated-runner
duan deliver scenario.yaml --target windows-x64
```

运行流程：

```text
read scenario manifest
resolve package dependencies
load package schema and metadata
validate entity/component/domain/reaction references
if package set changed:
  generate runner crate
  cargo build --release
execute runner with scenario path
write outputs under runs/
```

CLI 不解释业务逻辑，也不把 scenario 编译成 DUAN IR。真实算法始终来自 Rust package。

## Delivery Model

开发期和交付期必须分开。

### Development Mode

开发期使用源码包和生成 runner：

```text
Cargo registry crates
  -> editor reads duan-package.toml and schemas
  -> scenario editing
  -> generated runner
  -> cargo build --release
  -> run and benchmark
```

适用场景：

- 内部建模。
- 包开发。
- 性能调优。
- 自动化测试。
- 需要增删包或改 Rust 逻辑。

### Runtime Delivery

客户交付默认使用预编译 runner：

```text
delivery/
├── runner.exe
├── scenario/
│   ├── scenario.yaml
│   └── assets/
├── schemas/
├── runs/
├── license/
└── README.md
```

客户可以修改：

- 组件初值。
- 实体实例数量和位置。
- Domain 参数。
- 运行时间、步长和输出配置。
- 允许范围内的实验批次。

客户不能修改：

- Rust 逻辑源码。
- 新增未打包进 runner 的 Entity / Domain / Reaction 类型。
- 需要重新静态链接的 package set。

### SDK Delivery

如果客户需要开发自己的包，单独提供 SDK：

- `duan-core` 和 `duan-package` crate。
- 包模板。
- schema 生成工具。
- 示例 package。
- benchmark 和验证指南。

SDK Delivery 是开放开发能力，不是默认交付形态。

## Package Installation and Source Protection

编辑器下载一个包就能用，默认含义是从私有 Cargo registry 获取 crate，并读取 crate 内的 `duan-package.toml` 和 `schemas/`。这满足开发期和内部建模需求，但不等于客户交付时必须拿到源码。

安装流程：

```text
query private Cargo registry
download crate package
read duan-package.toml
read schemas/
update scenario package references
generate runner dependencies
cargo build --release
```

源码保护分两层：

- 内部开发和 SDK 用户：可以从私有 Cargo registry 拉源码 crate，并生成 runner。
- 客户运行交付：默认接收预编译 runner、scenario、assets 和只读 schema，不需要访问源码 crate。

第一阶段优先支持私有 Cargo registry + generated runner，确认 package/schema/scenario 抽象是否稳定。商业交付先走预编译 runner，不急于实现动态 ABI。

后续如果必须支持客户侧安装闭源能力包，再设计 native binary package：

```text
binary package = metadata + schema + signed native artifact
```

但该路线需要额外解决 ABI 稳定性、内存布局、panic 隔离、版本兼容、签名、卸载和批量访问性能，不进入第一阶段主线。

## Validation

验证分为 schema 验证、scenario 验证、runner 生成验证和运行验证。

### Package Validation

- package id 和 version 合法。
- Cargo crate 可从配置的 registry 解析。
- `duan-package.toml` 中的 package id/version 与 Cargo crate version 一致。
- schema 文件完整。
- package item id 在依赖闭包内唯一。
- package 声明的依赖版本与 Cargo dependency graph 一致。
- Component 字段类型、默认值、单位、范围合法。
- Component schema 与 `ScenarioComponent::decode` 能接受的字段一致。
- Domain 声明的 reads / writes 与 Rust 注册信息一致。
- Entity 默认 bundle 与组件 schema 一致。
- Entity schema 明确哪些组件是 required、optional 或 scenario-extendable。
- Reaction / Observer 引用的 Event 存在。
- editor metadata 不影响运行语义。

### Scenario Validation

- 依赖 package 可解析。
- scenario 引用的 package item id 无歧义。
- Entity type 存在。
- Component type 存在。
- Entity 组件初值满足 schema。
- Entity 组件覆盖规则明确，不隐式吞掉未知组件。
- Domain type 存在。
- Domain 参数满足 schema。
- Reaction / Observer type 存在。
- Domain read/write 冲突仍由 DUAN scheduler 最终裁定。
- 输出路径、实验批次和停止条件合法。

### Runner Validation

- `Cargo.lock` 与 generated `Cargo.toml` 一致。
- `Cargo.lock`、package set、feature set、target triple 和 profile 可复现。
- 构建失败能定位到具体依赖。
- 构建缓存不会复用错误 runner。

### Runtime Validation

- runner 能加载 scenario。
- 注册表覆盖 scenario 引用的所有类型。
- `World::builder` 通过 fallible build 装配成功。
- scenario entity factory 能正确应用默认 bundle 和 override bundle。
- `World::step` 遵守现有执行契约。
- 事件、日志、快照和指标按输出配置写入。

## Phasing

### Package and Scenario Foundation

- 定义 `duan-package` 注册 API。
- 定义 package item id、依赖声明、版本解析和冲突检测规则。
- 定义 crate 内 `duan-package.toml` 和 `schemas/` 的发布约定。
- 定义 package metadata 和 schema 格式。
- 定义 `ScenarioComponent`、component decode、entity factory、domain factory 和 reaction factory。
- 定义 scenario manifest schema。
- 为 `WorldBuilder` 增加 fallible build 路径，保留现有 `build()` 的手写 Rust 体验。
- 支持 package inspect 和 scenario validate。

### Cargo Registry Integration

- 配置私有 Cargo registry。
- 支持官方 crates 镜像和自有 DUAN crate 发布。
- 支持从 `.crate` 包读取 `duan-package.toml` 和 `schemas/`。
- 支持 generated runner 使用 registry dependencies。
- 支持开发模式通过 `[patch]` 或 workspace path override 指向本地源码。

### Generated Runner

- 实现 runner generator。
- 根据 package 依赖生成 `Cargo.toml`、`.cargo/config.toml` 和 `main.rs`。
- 实现 build cache，并以 `Cargo.lock` 作为构建复现依据。
- 支持 `duan runner generate`、`duan runner build`、`duan run`。

### Example Migration

- 把 `free_fall` 改造成 package + scenario 示例。
- 把 `naval_combat` 改造成 package + scenario 示例。
- 明确哪些组件可沉淀为基础 package，哪些实体和域保留在示例包。
- 增加跨包组合示例：组件来自基础包，实体来自实体包，域来自物理包，scenario 合并运行。

### Editor Foundation

- 支持安装 package。
- 支持搜索私有 Cargo registry 中的 DUAN crate。
- 支持读取 schema 并生成组件参数表单。
- 支持场景实体实例编辑。
- 支持显示 entity required / optional / extendable 组件边界。
- 支持 domain/reaction 装配。
- 支持触发 runner 构建和运行。

### Delivery

- 支持 `duan deliver` 生成预编译 runner 交付目录。
- 支持 schema 只读随包交付。
- 支持 license、assets、scenario 和输出目录整理。
- 明确客户可修改配置边界。

### Future Binary Packages

- 评估 native binary package。
- 设计稳定 ABI 和 host-owned context。
- 设计批量组件访问 API。
- 设计签名、版本兼容和崩溃隔离。
- 仅在静态 runner 主线稳定后推进。

## Design Rules

- Rust package 是仿真逻辑权威源。
- DUAN package 分发基于私有 Cargo registry，不另造默认包下载服务。
- 每个 DUAN package 必须是包含 `duan-package.toml` 和 `schemas/` 的 Rust crate。
- Scenario manifest 是场景装配权威源。
- Editor 只编辑 schema 暴露的配置和场景，不编辑业务算法。
- 最高性能路径必须是静态链接 Rust runner。
- 只改 scenario 不重新构建；改 package set 才重新构建。
- Generated runner 默认使用 registry dependencies；本地 path 只作为开发 override。
- `Cargo.lock` 是 runner 依赖复现的权威锁文件。
- 通用化优先通过基础 Component package 和通用 Domain package 完成。
- Entity 通用化要谨慎，业务味强的实体留在业务包。
- 实体包和域包若要共享组件，必须依赖同一个组件包，不能复制同名 Rust 类型。
- Package-facing API 只能服务装配和 schema，不得把 `duan-core` 改成动态字段运行时。
- Scenario 装配阶段可以动态查找 item id，`World::step` 热路径不得依赖字符串查找。
- 构建和装配错误必须能返回结构化诊断，不能只靠 panic 暴露给 Editor。
- 客户交付默认给预编译 runner，不要求交付源码。
- Binary package 和动态 ABI 是后续扩展，不作为第一阶段主线。
- 所有运行仍服从 DUAN 的 `Belief / Intent / Reality` 和 `World::step` 契约。
