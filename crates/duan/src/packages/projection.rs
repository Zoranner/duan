//! 组件与事件投影契约
//!
//! 投影层把运行时组件和事件转换成场景值模型，供输出、编辑器和测试消费。
//! runtime 本身不依赖 serde，投影只在 packages 层注册和执行。

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::packages::ItemId;
use crate::runtime::{EntityId, World, WorldBuilder};
use crate::scenario::Value;

/// 把 Rust 值转换成场景值
///
/// 宏生成的投影器通过该 trait 读取字段，事件里的 `EntityId` 也走同一入口。
pub trait ProjectValue {
    fn project_value(&self) -> Value;
}

impl ProjectValue for bool {
    fn project_value(&self) -> Value {
        Value::from(*self)
    }
}

macro_rules! impl_project_integer {
    ($($ty:ty),* $(,)?) => {
        $(impl ProjectValue for $ty {
            fn project_value(&self) -> Value {
                Value::from(*self as i64)
            }
        })*
    };
}

impl_project_integer!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);

macro_rules! impl_project_float {
    ($($ty:ty),* $(,)?) => {
        $(impl ProjectValue for $ty {
            fn project_value(&self) -> Value {
                Value::from(*self as f64)
            }
        })*
    };
}

impl_project_float!(f32, f64);

impl ProjectValue for String {
    fn project_value(&self) -> Value {
        Value::from(self.clone())
    }
}

impl ProjectValue for EntityId {
    fn project_value(&self) -> Value {
        Value::from(self.to_string())
    }
}

/// 把单个实体上的组件投影成场景值
pub trait ComponentProjector: Send + Sync {
    /// 组件条目 id
    fn item_id(&self) -> &'static str;

    /// 实体缺少该组件时返回 `None`
    fn project(&self, world: &World, entity: EntityId) -> Option<Value>;
}

/// 事件投影的写入端
pub trait EventSink: Send + Sync {
    /// 记录一条事件投影
    fn record(&self, event_id: &'static str, value: Value);
}

/// 把事件类型安装到世界
pub trait EventProjector: Send + Sync {
    /// 事件条目 id
    fn item_id(&self) -> &'static str;

    /// 安装观察者，把事件写入 sink
    fn install(&self, builder: WorldBuilder, sink: Arc<dyn EventSink>) -> WorldBuilder;
}

/// 投影注册表
///
/// 组件和事件都按条目 id 排序，保证输出顺序稳定。
#[derive(Default)]
pub struct ProjectionRegistry {
    components: BTreeMap<ItemId, Box<dyn ComponentProjector>>,
    events: BTreeMap<ItemId, Box<dyn EventProjector>>,
}

/// 宏生成的投影注册项
///
/// 由 inventory 收集，`ProjectionRegistry::from_inventory` 统一实例化。
pub struct ProjectionRegistration {
    component: Option<fn() -> Box<dyn ComponentProjector>>,
    event: Option<fn() -> Box<dyn EventProjector>>,
}

impl ProjectionRegistration {
    pub const fn component(factory: fn() -> Box<dyn ComponentProjector>) -> Self {
        Self {
            component: Some(factory),
            event: None,
        }
    }

    pub const fn event(factory: fn() -> Box<dyn EventProjector>) -> Self {
        Self {
            component: None,
            event: Some(factory),
        }
    }
}

inventory::collect!(ProjectionRegistration);

impl ProjectionRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// 从宏注册项构建注册表
    pub fn from_inventory() -> Self {
        let mut registry = Self::new();
        for registration in inventory::iter::<ProjectionRegistration> {
            if let Some(factory) = registration.component {
                registry.register_component(factory());
            }
            if let Some(factory) = registration.event {
                registry.register_event(factory());
            }
        }
        registry
    }

    /// 注册组件投影，同 id 后注册的覆盖先注册的
    pub fn register_component(&mut self, projector: Box<dyn ComponentProjector>) {
        let id = ItemId::new(projector.item_id()).expect("projector item id is valid");
        self.components.insert(id, projector);
    }

    /// 注册事件投影，同 id 后注册的覆盖先注册的
    pub fn register_event(&mut self, projector: Box<dyn EventProjector>) {
        let id = ItemId::new(projector.item_id()).expect("projector item id is valid");
        self.events.insert(id, projector);
    }

    /// 按条目 id 升序遍历组件投影
    pub fn components(&self) -> impl Iterator<Item = &dyn ComponentProjector> {
        self.components.values().map(|projector| projector.as_ref())
    }

    /// 按条目 id 升序遍历事件投影
    pub fn events(&self) -> impl Iterator<Item = &dyn EventProjector> {
        self.events.values().map(|projector| projector.as_ref())
    }

    /// 按条目 id 查找组件投影
    pub fn component(&self, item_id: &str) -> Option<&dyn ComponentProjector> {
        let id = ItemId::new(item_id).ok()?;
        self.components.get(&id).map(|projector| projector.as_ref())
    }

    /// 按条目 id 查找事件投影
    pub fn event(&self, item_id: &str) -> Option<&dyn EventProjector> {
        let id = ItemId::new(item_id).ok()?;
        self.events.get(&id).map(|projector| projector.as_ref())
    }

    /// 投影实体上所有已注册组件
    ///
    /// 只包含注册过的投影器；未注册的组件和 Belief 组件不会出现在结果中。
    pub fn project_entity(&self, world: &World, entity: EntityId) -> BTreeMap<String, Value> {
        self.components
            .iter()
            .filter_map(|(id, projector)| {
                projector
                    .project(world, entity)
                    .map(|value| (id.as_str().to_owned(), value))
            })
            .collect()
    }
}
