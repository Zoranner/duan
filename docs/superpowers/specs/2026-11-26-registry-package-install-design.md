# DUAN 注册表包安装与安装缓存设计

## 状态

- 日期：2026-11-26
- 状态：第一期已实施，第二期待实施
- 范围：注册表包的版本解析、场景锁 v2、安装缓存、包能力清单导出、编辑器消费边界
- 不在本次范围：编辑器实现、远端仓库切换、实际发布、包签名
- 前置设计：`2026-11-25-duan-library-surface-design.md`（公开包边界）、`docs/platform-design.md`（长期设计）

## 结论

分两期落地。

第一期只做注册表安装和锁。目标是让已发布的 DUAN 包能被场景引用，版本和校验和可复现。这一期不需要新的元数据文件，`Cargo.toml` 和 `duan.lock` 足够。

第二期做包能力清单 `duan.json` 和安装缓存。目标是让编辑器和其他不编译包的消费者能离线读取组件、字段、实体、领域的能力定义。

```text
第一期  duan install  ->  duan.lock  ->  duan generate/build/run
第二期  duan package export  ->  duan.json  ->  .duan/packages/  ->  编辑器与交付
```

两期都遵守同一条原则：Rust 源码是唯一事实来源，其他文件都是派生数据。

## 现状约束

- 场景清单已经支持 `packages[].version`，`packages[].path`，`packages[].registry` 和 `packages[].features`
- `crates/duan/src/scenario/validation.rs` 要求 registry 包必须有版本
- `crates/duan-cli/src/commands.rs` 的 `run_generate` 使用命令行传入的单一 registry，忽略包级 `registry`
- `crates/duan/src/scenario/lock.rs` 的锁 v1 记录 id，版本，来源和特性，但 checksum 与 cache_version 恒为空
- `ScenarioLock::validate` 用整体相等比较，区分不了清单里的版本要求和锁里的精确版本
- `run_generate` 每次都用清单重写锁，会把安装阶段写入的 checksum 覆盖掉
- 运行器构建在存在 `Cargo.lock` 时使用 `--locked`，Cargo 层面的可复现已经具备
- 交付包已经按场景项目根目录布局，包含场景文件，锁，许可证，schema，资产和输出目录

这些约束决定了第一步不是加缓存，而是先把锁的语义改成“清单声明要求，锁记录精确结果”。

## 第一期：注册表安装与锁

### 用户流程

```text
duan install scenario.duan
  解析并下载包
  写 duan.lock

duan generate scenario.duan
  读 duan.lock 的精确版本
  写运行器工程

duan build scenario.duan
duan run scenario.duan
```

`generate` 保持离线，不访问网络。需要解析新版本时，先执行 `install`。

### 锁 v2

文件名保持 `duan.lock`，内容改为 JSON。

锁是生成物，字段是结构化的，JSON 解析和比对都直接。文件名不变，避免每个引用点改名，内容格式由顶层 `version` 判定，包版本位于 `packages[].version`。

```json
{
  "version": 2,
  "registries": {
    "duan-private": "sparse+https://registry.example.com/api/v1/crates/"
  },
  "packages": [
    {
      "id": "example-naval-core",
      "requirement": "^0.1",
      "version": "0.1.3",
      "source": "registry:duan-private",
      "checksum": "sha256:3b9f0c2e7a5d41c8b6e0f2a4d7c9e1b8a3f5d6c7e8b9a0f1c2d3e4b5a6c7d8e9",
      "features": []
    },
    {
      "id": "example-naval-motion",
      "source": "path:../../packages/naval-combat/maneuver",
      "features": []
    }
  ]
}
```

规则：

- `requirement` 是清单里的原始要求，只用于展示和校验
- `version` 是解析后的精确版本
- 校验锁时用 `semver` 判断 `version` 是否满足 `requirement`，不做字符串相等
- path 包记录相对路径，不写版本和 checksum
- `registries` 记录本次用到的仓库索引，换机器时可以还原
- 0.1 阶段不保留 v1 读取路径，两个示例的锁文件重新生成

### 版本解析

`duan install` 不实现 registry 协议，全部交给 Cargo：

```text
在系统临时目录建一个解析 crate
  写 Cargo.toml，列出所有 registry 包和版本要求
  写 .cargo/config.toml，写入场景用到的 registry
  cargo metadata --format-version 1
  cargo fetch
  读临时 Cargo.lock 得到精确版本和 checksum
  写 duan.lock
  删除临时目录
```

私有仓库的认证由 Cargo 的 credentials 和 `CARGO_REGISTRIES_*` 环境变量处理。DUAN 不读取也不保存 token。

不把解析塞进 `generate` 的原因：`generate` 必须离线，同一份清单和锁在任何机器上产出同一份运行器工程。网络解析放在 `install` 里，失败只影响安装，不影响生成。

### 命令行为

```text
duan install <scenario> [--locked] [--offline] [--registry <name>=<index>]
```

- 无锁：按清单要求解析，写锁
- `--locked`：要求锁存在且锁定版本满足当前清单要求，只下载不重新解析
- `--offline`：只用 Cargo 本地缓存，缺包直接报错
- `--registry`：补充或覆盖清单里未写索引的仓库

registry 索引只从场景项目的 `.cargo/config.toml` 和命令行 `--registry` 解析。都找不到时报错，不读取 Cargo 全局配置，也不内置默认地址。这样锁里的仓库配置总是完整的。

`generate` 的行为调整：

- registry 包在锁里找不到精确版本时报错，提示先执行 `duan install`
- 生成运行器时使用锁里的精确版本，不使用清单里的要求字符串
- 用锁里的 `registries` 写运行器的 `.cargo/config.toml`
- 不再重写已存在的锁，只有 `install` 写锁
- 不再需要 `--registry-name` 和 `--registry-index`，仓库配置从锁读取

第一期运行器只写一个注册表配置。锁里出现多个注册表时 `generate` 直接报错，等运行器支持多仓库后再放开。

`validate` 保持结构校验，不访问网络。

### 错误

需要明确区分：

- 清单要求无法满足
- 仓库未配置
- 解析失败
- 下载失败
- checksum 与锁不一致
- 锁过期
- 离线缓存缺失

每条错误都带上包 id，要求字符串和实际版本，避免只报解析失败。

### 测试

- 锁的读写和 semver 校验用单元测试覆盖，不访问网络
- 解析逻辑放在 `PackageResolver` 接口后面，单测用假实现覆盖成功，无解和 checksum 不一致
- 默认门禁不访问网络，示例场景继续使用 path 包
- 真实仓库只在手动集成时验证一次，结果写进交付说明

## 第二期：能力清单与安装缓存

### 为什么需要

运行器能从编译后的包拿到 schema，但下面这些消费者不能：

- 编辑器在另一个仓库，TypeScript 实现，没有 Rust 工具链
- 场景校验需要在不链接包的情况下检查 item id 和字段
- 交付包需要把字段范围和单位交给客户
- `duan inspect` 需要在没有源码的机器上工作

### 生成链

```text
属性宏展开
  -> ITEM_ID 常量，catalog_item()，inventory 注册
  -> 编译进包
  -> 包导出的 package() 调用 Package::collect
  -> 导出工具序列化
  -> duan.json
```

关键事实：

- 宏不写文件，只生成 Rust 代码
- `ITEM_ID` 由 `concat!(env!("CARGO_PKG_NAME"), "/", id)` 在编译期拼出
- 字段的 label，default，range 和 unit 都是展开时写死的字面量
- 导出必须编译，因为 `cfg`，feature 和类型信息只有编译后才知道

导出工具的做法：

```text
建临时 crate，依赖目标包
main.rs 调用目标包导出的 package()，序列化到 stdout
cargo run --quiet
写入 duan.json
```

源码包用 path 依赖，已发布包用 registry 依赖加精确版本。两种情况共用同一份导出代码。

### 文件形状

一个包只有一个能力清单文件 `duan.json`，放在包根目录。

不再有 `duan.toml`，不再有 `schemas/` 目录，schema 内联在清单里。

```json
{
  "version": 1,
  "package": {
    "id": "example-freefall-physics",
    "version": "0.1.0"
  },
  "provides": {
    "components": [
      {
        "id": "example-freefall-physics/position-2",
        "label": "Position",
        "class": "reality",
        "fields": {
          "x": {
            "label": "X",
            "type": "float",
            "default": 0.0,
            "range": { "min": -10000.0, "max": 10000.0 },
            "unit": "m",
            "control": "number",
            "order": 1
          }
        }
      }
    ],
    "entities": [],
    "domains": [],
    "events": [],
    "reactions": [],
    "observers": []
  }
}
```

约定：

- 顶层 `version` 是清单格式版本，包版本位于 `package.version`
- 空的条目组保留为空数组
- 字段类型只允许 `bool`，`integer`，`float` 和 `text`
- 不记录包级展示名，包 id 是稳定标识
- 不记录包对包的依赖，Cargo 已经表达

### 导出与漂移检查

```text
duan package export --manifest-path <Cargo.toml> [--out <dir>]
```

- 生成或覆盖 `duan.json`
- 包必须在 `include` 里包含 `duan.json`，否则 `cargo package` 不会带上
- `duan.json` 提交进仓库，但按生成物管理
- 发布 CI 重新导出并比对，有差异就失败

这样既能审查 schema 变化，又不会出现“仓库里是旧声明，发布包里是新代码”。

### 安装缓存

第二期才开始有 DUAN 自己的安装缓存：

```text
.duan/packages/
  example-freefall-physics/
    0.1.0/
      duan.json
```

- 不设 `index.json`，目录本身是索引
- 不设 `install.json`，来源和 checksum 在 `duan.lock`
- 缓存复用条件是包 id，精确版本和 `duan.json` 内容一致
- 缓存是本地数据，不提交进仓库
- 写入先落临时目录，成功后原子重命名
- `--offline` 时只读缓存和 Cargo 本地缓存

### 编辑器与交付

- 编辑器读 `.duan/packages`，不读 Rust 源码
- `duan generate` 在缓存缺失时提示先执行 `install`
- `duan deliver` 从安装缓存里的 `duan.json` 渲染交付包的 `schemas/`，交付结构保持不变

交付包里的 `schemas/` 是交付产物，不是包的源文件。第二期之后，场景目录不再手放 schema。

### 前置改动

- `ComponentDescriptor` 增加组件类别字段，让 `duan.json` 能表达 `belief`，`intent` 和 `reality`
- 在 `duan::packages` 增加导出用 DTO 和映射，DTO 是外部契约，不复用内部 serde 形状
- 把 `duan.toml` 读取路径收敛到 `duan.json`，`duan inspect` 同步切换
- `duan package export` 命令和漂移测试

## 命名与格式约定

| 文件 | 谁写 | 格式 | 职责 |
| --- | --- | --- | --- |
| `scenario.duan` | 作者 | YAML | 场景装配 |
| `Cargo.toml` | 作者 | TOML | Cargo 编译和依赖 |
| `duan.json` | 工具 | JSON | 包能力清单 |
| `duan.lock` | 工具 | JSON | 场景精确版本 |

规则：手写的用 YAML，Cargo 强制的用 TOML，工具生成的用 JSON。每个概念只有一份数据。

## 取舍

| 选项 | 结论 | 理由 |
| --- | --- | --- |
| 手写 `duan.json` 声明能力 | 不做 | 和宏属性重复，改一边忘一边不会报错 |
| 把 schema 放进 `Cargo.toml` 的 `[package.metadata.duan]` | 不做 | Cargo.toml 是输入文件，生成内容无法回写 |
| 安装时编译包再提取能力 | 不做 | 安装变慢，消费方被迫装 Rust 工具链 |
| 保留 `duan.toml` 加 `schemas/` 目录 | 不做 | 同一份数据两种表示，校验和交付容易读到旧值 |
| 安装缓存里放 `index.json` | 不做 | 目录本身就是索引，多一份清单会漂移 |
| 锁继续用 v1 字符串比较 | 不做 | 无法区分版本要求和精确版本，也会覆盖 checksum |

## 明确不做

- 不实现自定义 registry 客户端
- 不在安装时编译包
- 不把 schema 写进 `Cargo.toml`
- 不保留 `duan.toml` 和 `schemas/` 作为包内第二份声明
- 不做包签名和内容审计链
- 第一期不引入 `.duan/packages/`

## 实施顺序

```text
第一期
  锁 v2 结构与 semver 校验
  install 命令与解析
  generate 接锁

第二期
  组件类别字段
  导出 DTO 与映射
  duan package export 与漂移检查
  安装缓存
  编辑器接入
  deliver 渲染 schemas
```

每一步都能独立验证，不把网络依赖放进默认门禁。

## 验收

| 场景 | 期望 |
| --- | --- |
| path 包场景 | 不执行 install 也能生成和构建，行为和现在一致 |
| 首次 install | 写出锁 v2，包含精确版本和 checksum |
| 再次 install | 版本未变时结果稳定，不重复下载 |
| 清单版本要求变化 | install 更新锁，旧的精确版本被替换 |
| 锁与清单冲突 | generate 和 build 拒绝，提示重新 install |
| 离线安装 | 缓存完整时成功，缺包时报明确错误 |
| 导出 | `duan.json` 与源码一致，漂移检查能发现手改 |

## 未决问题

- 多仓库场景下，同名包出现在两个仓库时的优先级
- 是否需要在锁里记录 Cargo 的源替换配置
- 编辑器是否需要按 feature 过滤能力清单

这些问题不阻塞第一期。前两个在接入第二个仓库前定，第三个在编辑器开工时定。
