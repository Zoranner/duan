//! 世界快照
//!
//! [`Snapshot`] 是阶段性的只读冻结截面（README：快照 / `Snapshot`）。
//! 它提供只读的跨实体视图，确保同一阶段内所有读取都基于一致的稳定视图。
//!
//! # 可见性规则
//!
//! | 术语（中文） | Rust trait | Snapshot 可见性 |
//! |-----------|-----------|-------------------|
//! | 认知 | Belief | 不可见（对外封闭）  |
//! | 意图 | Intent | 可见（只读）        |
//! | 事实 | Reality | 可见（只读）        |
//!
//! 认知（`Belief`）类型不进入快照，因此域和其他实体无法访问另一实体的认知数据。

use crate::entity::id::EntityId;
use crate::storage::FrozenStorage;
use crate::Component;
use std::sync::Arc;

/// 世界快照（只读冻结视图，README：快照 / `Snapshot`）
///
/// 框架会在实体阶段前构建 `S0`，在域阶段前构建 `S1`。
/// 实体与域都只会读取各自阶段绑定的快照；同一快照在该阶段内保持不变。
pub struct Snapshot {
    storage: Arc<FrozenStorage>,
}

impl Snapshot {
    pub(crate) fn from_frozen(storage: Arc<FrozenStorage>) -> Self {
        Self { storage }
    }

    pub fn get<T: Component>(&self, id: EntityId) -> Option<&T> {
        self.storage.get::<T>(id)
    }

    pub fn iter<T: Component>(&self) -> impl Iterator<Item = (EntityId, &T)> {
        self.storage.iter::<T>()
    }

    pub fn contains<T: Component>(&self, id: EntityId) -> bool {
        self.storage.contains::<T>(id)
    }
}
