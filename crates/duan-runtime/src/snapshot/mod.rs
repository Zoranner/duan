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
use crate::storage::{FrozenIter2, FrozenIter3, FrozenStorage};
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

    pub fn iter2<A: Component, B: Component>(&self) -> FrozenIter2<'_, A, B> {
        self.storage.iter2::<A, B>()
    }

    pub fn iter3<A: Component, B: Component, C: Component>(&self) -> FrozenIter3<'_, A, B, C> {
        self.storage.iter3::<A, B, C>()
    }

    pub fn contains<T: Component>(&self, id: EntityId) -> bool {
        self.storage.contains::<T>(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::Storage;

    #[derive(Clone, Debug, PartialEq)]
    struct IntentValue(u32);
    crate::intent!(IntentValue);

    #[derive(Clone, Debug, PartialEq)]
    struct Position(u32);
    crate::reality!(Position);

    #[derive(Clone, Debug, PartialEq)]
    struct Velocity(u32);
    crate::reality!(Velocity);

    fn make_id(index: u32) -> EntityId {
        EntityId::new(0, 0, index)
    }

    #[test]
    fn snapshot_iter2_and_iter3_join_entities_with_all_components() {
        let mut storage = Storage::new();
        let first = make_id(1);
        let second = make_id(2);
        let missing_velocity = make_id(3);

        storage.insert(first, Position(10));
        storage.insert(first, Velocity(11));
        storage.insert(first, IntentValue(12));
        storage.insert(second, Position(20));
        storage.insert(second, Velocity(21));
        storage.insert(second, IntentValue(22));
        storage.insert(missing_velocity, Position(30));
        storage.insert(missing_velocity, IntentValue(32));

        let snapshot = Snapshot::from_frozen(Arc::new(storage.freeze_visible()));

        let pairs: Vec<_> = snapshot
            .iter2::<Position, Velocity>()
            .map(|(id, pos, vel)| (id, pos.0, vel.0))
            .collect();
        let triples: Vec<_> = snapshot
            .iter3::<Position, Velocity, IntentValue>()
            .map(|(id, pos, vel, intent)| (id, pos.0, vel.0, intent.0))
            .collect();

        assert_eq!(pairs, vec![(first, 10, 11), (second, 20, 21)]);
        assert_eq!(triples, vec![(first, 10, 11, 12), (second, 20, 21, 22)]);
    }
}
