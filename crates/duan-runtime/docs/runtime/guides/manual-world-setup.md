# 手写 World 装配

本文档说明不使用平台 scenario manifest 时，如何直接用 Rust 装配 `World`、域和初始实体。

平台层的 `scenario.duan`、`duan.lock`、包安装缓存和 runner 生成不属于 runtime 文档范围。runtime 只关心最终得到的 `World` 如何执行。

## 装配内容

一次手写装配通常包括：

- 定义组件类型；
- 定义实体模板和初始组件 bundle；
- 定义域和读写边界；
- 注册事件处理器；
- 创建 `World`；
- 生成初始实体；
- 调用 `World::step(delta_time)` 推进仿真。

## 最小流程

```rust
use duan_runtime::{ComponentBundle, Domain, DomainContext, Entity, World};

#[derive(Clone, Default)]
struct Position {
    y: f64,
}
duan_runtime::reality!(Position);

struct Ball;

impl Entity for Ball {
    fn bundle() -> impl ComponentBundle + Send + 'static {
        (Position { y: 10.0 },)
    }
}

struct Gravity;

impl Domain for Gravity {
    type Writes = duan_runtime::component_set!(Position);
    type Reads = duan_runtime::component_set!(Position);
    type After = duan_runtime::domain_set!();

    fn compute(&mut self, ctx: &mut DomainContext<Self>, delta_time: f64) {
        let ids: Vec<_> = ctx.entities::<Position>().collect();

        for id in ids {
            let Some(position) = ctx.get_mut::<Position>(id) else {
                continue;
            };

            position.y -= 9.8 * delta_time;
        }
    }
}

let mut world = World::builder().domain(Gravity).build();
let ball = world.spawn::<Ball>();

world.step(0.016);

let position = world.get::<Position>(ball).unwrap();
assert!(position.y < 10.0);
```

## 装配顺序

推荐按这个顺序组织手写装配：

1. 定义所有组件语义，明确哪些是 `Belief`、`Intent`、`Reality`。
2. 定义实体的默认 bundle。
3. 定义域的 `Reads`、`Writes`、`After`。
4. 用 `World::builder()` 注册域、Reaction、Observer 和宿主插件。
5. `build()` 或 `try_build()` 得到 `World`。
6. 通过 `spawn` 创建初始实体。
7. 根据需要用 `inspect_mut()` 做宿主层初始修正。
8. 进入 `step` 循环。

`build()` 适合手写 Rust 示例和测试，构建失败会 panic。`try_build()` 适合 CLI、Editor、generated runner 等宿主入口，能返回结构化构建错误。

## 初始状态

实体的固定初始状态应放在 `Entity::bundle()` 中。宿主侧临时参数、测试夹具或外部配置转换出的初值，可以在 `spawn` 后通过 `inspect_mut()` 写入。

域内业务事实仍应由声明 `Writes` 的域负责裁定。`inspect_mut()` 是宿主装配和测试辅助入口，不应该反过来定义长期业务真值。

## 与平台 Scenario 的关系

平台层 scenario manifest 最终也会完成类似装配：选择包、安装域、注册事件处理器、创建实体、应用组件初值。

区别在于手写装配直接写 Rust，scenario manifest 只引用已经存在的 Rust package capability。runtime 不解释 manifest，也不把 manifest 当成业务算法来源。
