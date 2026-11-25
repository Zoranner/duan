//! 组件存储
//!
//! 按组件类型密集存储，提供 O(1) 访问和良好的缓存局部性。

mod dirty;
mod frozen;

use crate::entity::id::EntityId;
use crate::{Component, ComponentKind};
use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::Arc;

pub use dirty::DirtySet;
pub use frozen::{
    AnyFrozenStorage, FrozenComponentStorage, FrozenIter, FrozenIter2, FrozenIter3, FrozenStorage,
};

// ──── AnyStorage：类型擦除的组件存储接口 ─────────────────────────────────

pub(crate) trait AnyStorage: Send + Sync {
    fn remove_entity(&mut self, id: EntityId);
    fn remove_entities(&mut self, ids: &[EntityId]) {
        for id in ids {
            self.remove_entity(*id);
        }
    }
    fn kind(&self) -> ComponentKind;
    fn storage_type_id(&self) -> TypeId;
    fn clone_box(&self) -> Box<dyn AnyStorage>;
    fn clone_for_snapshot_box(&self) -> Option<Box<dyn AnyStorage>>;
    fn freeze_box(&self) -> Option<Arc<dyn AnyFrozenStorage>>;
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

// ──── ComponentStorage<T>：单类型密集存储 ────────────────────────────────

/// 单类型组件密集存储
///
/// 连续内存布局，通过 sparse/dense 双索引实现 O(1) 随机访问和高效迭代。
pub struct ComponentStorage<T: Component> {
    /// 密集数组：连续内存，缓存友好
    dense: Vec<T>,
    /// 密集数组对应的 EntityId（与 dense 等长）
    dense_ids: Vec<EntityId>,
    /// EntityId.local_index → dense 槽位（None 表示不存在）
    sparse: Vec<Option<u32>>,
}

impl<T: Component> ComponentStorage<T> {
    pub fn new() -> Self {
        Self {
            dense: Vec::new(),
            dense_ids: Vec::new(),
            sparse: Vec::new(),
        }
    }

    fn ensure_sparse(&mut self, index: usize) {
        if self.sparse.len() <= index {
            self.sparse.resize(index + 1, None);
        }
    }

    pub fn insert(&mut self, id: EntityId, value: T) {
        let idx = id.local_index() as usize;
        self.ensure_sparse(idx);

        if let Some(slot) = self.sparse[idx] {
            let slot = slot as usize;
            if self.dense_ids[slot] == id {
                self.dense[slot] = value;
                return;
            }

            self.remove_by_slot(idx, slot);
            self.ensure_sparse(idx);
            let slot = self.dense.len() as u32;
            self.dense.push(value);
            self.dense_ids.push(id);
            self.sparse[idx] = Some(slot);
        } else {
            let slot = self.dense.len() as u32;
            self.dense.push(value);
            self.dense_ids.push(id);
            self.sparse[idx] = Some(slot);
        }
    }

    pub fn get(&self, id: EntityId) -> Option<&T> {
        let idx = id.local_index() as usize;
        let slot = *self.sparse.get(idx)?.as_ref()?;
        if self.dense_ids[slot as usize] != id {
            return None;
        }
        Some(&self.dense[slot as usize])
    }

    pub fn get_mut(&mut self, id: EntityId) -> Option<&mut T> {
        let idx = id.local_index() as usize;
        let slot = *self.sparse.get(idx)?.as_ref()?;
        if self.dense_ids[slot as usize] != id {
            return None;
        }
        Some(&mut self.dense[slot as usize])
    }

    pub fn contains(&self, id: EntityId) -> bool {
        let idx = id.local_index() as usize;
        self.sparse
            .get(idx)
            .and_then(|s| s.as_ref())
            .is_some_and(|slot| self.dense_ids[*slot as usize] == id)
    }

    pub fn remove(&mut self, id: EntityId) {
        let idx = id.local_index() as usize;
        let Some(slot) = self.sparse.get(idx).copied().flatten() else {
            return;
        };

        let slot = slot as usize;
        if self.dense_ids[slot] != id {
            return;
        }

        self.remove_by_slot(idx, slot);
    }

    fn remove_by_slot(&mut self, sparse_idx: usize, slot: usize) {
        let last = self.dense.len() - 1;

        if slot != last {
            self.dense.swap(slot, last);
            self.dense_ids.swap(slot, last);
            let moved_id = self.dense_ids[slot];
            self.sparse[moved_id.local_index() as usize] = Some(slot as u32);
        }

        self.dense.pop();
        self.dense_ids.pop();
        self.sparse[sparse_idx] = None;
    }

    pub fn iter(&self) -> impl Iterator<Item = (EntityId, &T)> {
        self.dense_ids.iter().copied().zip(self.dense.iter())
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (EntityId, &mut T)> {
        self.dense_ids.iter().copied().zip(self.dense.iter_mut())
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.dense.len()
    }

    #[cfg(test)]
    pub fn is_empty(&self) -> bool {
        self.dense.is_empty()
    }
}

impl<T: Component> Default for ComponentStorage<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: Component> AnyStorage for ComponentStorage<T> {
    fn remove_entity(&mut self, id: EntityId) {
        self.remove(id);
    }

    fn kind(&self) -> ComponentKind {
        T::KIND
    }

    fn storage_type_id(&self) -> TypeId {
        TypeId::of::<T>()
    }

    fn clone_box(&self) -> Box<dyn AnyStorage> {
        Box::new(ComponentStorage {
            dense: self.dense.clone(),
            dense_ids: self.dense_ids.clone(),
            sparse: self.sparse.clone(),
        })
    }

    fn clone_for_snapshot_box(&self) -> Option<Box<dyn AnyStorage>> {
        if T::KIND == ComponentKind::Belief {
            return None;
        }
        Some(self.clone_box())
    }

    fn freeze_box(&self) -> Option<Arc<dyn AnyFrozenStorage>> {
        if T::KIND == ComponentKind::Belief {
            return None;
        }

        Some(Arc::new(FrozenComponentStorage {
            dense: Arc::new(self.dense.clone()),
            dense_ids: Arc::new(self.dense_ids.clone()),
            sparse: Arc::new(self.sparse.clone()),
        }))
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

// ──── Storage：TypeId 管理所有 ComponentStorage ───────────────────────────

/// 世界组件存储（README：存储 / `Storage`）
///
/// 以 TypeId 为键管理所有类型的 ComponentStorage，
/// 提供统一的类型安全 get/insert/remove 接口。
pub struct Storage {
    storages: HashMap<TypeId, Box<dyn AnyStorage>>,
    dirty: DirtySet,
}

impl Storage {
    pub fn new() -> Self {
        Self {
            storages: HashMap::new(),
            dirty: DirtySet::default(),
        }
    }

    fn get_storage<T: Component>(&self) -> Option<&ComponentStorage<T>> {
        self.storages
            .get(&TypeId::of::<T>())?
            .as_any()
            .downcast_ref::<ComponentStorage<T>>()
    }

    fn get_or_create_storage<T: Component>(&mut self) -> &mut ComponentStorage<T> {
        self.storages
            .entry(TypeId::of::<T>())
            .or_insert_with(|| Box::new(ComponentStorage::<T>::new()))
            .as_any_mut()
            .downcast_mut::<ComponentStorage<T>>()
            .expect("TypeId mismatch — should never happen")
    }

    pub fn insert<T: Component>(&mut self, id: EntityId, value: T) {
        self.get_or_create_storage::<T>().insert(id, value);
        if T::KIND != ComponentKind::Belief {
            self.dirty.mark_visible(TypeId::of::<T>());
        }
    }

    pub fn get<T: Component>(&self, id: EntityId) -> Option<&T> {
        self.get_storage::<T>()?.get(id)
    }

    pub fn get_mut<T: Component>(&mut self, id: EntityId) -> Option<&mut T> {
        if T::KIND != ComponentKind::Belief {
            self.dirty.mark_visible(TypeId::of::<T>());
        }

        self.storages
            .get_mut(&TypeId::of::<T>())?
            .as_any_mut()
            .downcast_mut::<ComponentStorage<T>>()?
            .get_mut(id)
    }

    pub fn get_pair_mut<A: Component, B: Component>(
        &mut self,
        id: EntityId,
    ) -> Option<(&mut A, &mut B)> {
        let a_type = TypeId::of::<A>();
        let b_type = TypeId::of::<B>();
        if a_type == b_type {
            return None;
        }

        if A::KIND != ComponentKind::Belief {
            self.dirty.mark_visible(a_type);
        }
        if B::KIND != ComponentKind::Belief {
            self.dirty.mark_visible(b_type);
        }

        let a_storage = self.storages.get_mut(&a_type)?.as_any_mut() as *mut dyn Any;
        let b_storage = self.storages.get_mut(&b_type)?.as_any_mut() as *mut dyn Any;

        // Safety:
        // - `a_type != b_type`, so the two lookups target distinct storage slots.
        // - Between the raw-pointer capture and use, we do not mutate the HashMap shape.
        // - Each pointer is immediately downcast and used to fetch the same entity's components.
        unsafe {
            let a = (&mut *a_storage)
                .downcast_mut::<ComponentStorage<A>>()?
                .get_mut(id)?;
            let b = (&mut *b_storage)
                .downcast_mut::<ComponentStorage<B>>()?
                .get_mut(id)?;
            Some((a, b))
        }
    }

    pub fn remove_component<T: Component>(&mut self, id: EntityId) {
        if T::KIND != ComponentKind::Belief {
            self.dirty.mark_visible(TypeId::of::<T>());
        }

        if let Some(s) = self.storages.get_mut(&TypeId::of::<T>()) {
            s.remove_entity(id);
        }
    }

    pub fn remove_entity(&mut self, id: EntityId) {
        for storage in self.storages.values_mut() {
            if storage.kind() != ComponentKind::Belief {
                self.dirty.mark_visible(storage.storage_type_id());
            }
            storage.remove_entity(id);
        }
    }

    pub(crate) fn remove_entities(&mut self, ids: &[EntityId]) {
        if ids.is_empty() {
            return;
        }

        for storage in self.storages.values_mut() {
            if storage.kind() != ComponentKind::Belief {
                self.dirty.mark_visible(storage.storage_type_id());
            }
            storage.remove_entities(ids);
        }
    }

    pub fn iter<T: Component>(&self) -> impl Iterator<Item = (EntityId, &T)> {
        self.get_storage::<T>()
            .map(|s| s.iter())
            .into_iter()
            .flatten()
    }

    pub fn iter_mut<T: Component>(&mut self) -> impl Iterator<Item = (EntityId, &mut T)> {
        if T::KIND != ComponentKind::Belief {
            self.dirty.mark_visible(TypeId::of::<T>());
        }

        self.storages
            .get_mut(&TypeId::of::<T>())
            .and_then(|s| s.as_any_mut().downcast_mut::<ComponentStorage<T>>())
            .map(|s| s.iter_mut())
            .into_iter()
            .flatten()
    }

    pub fn clone_all(&self) -> Self {
        Self {
            storages: self
                .storages
                .iter()
                .map(|(k, v)| (*k, v.clone_box()))
                .collect(),
            dirty: self.dirty.clone(),
        }
    }

    pub fn clone_for_snapshot(&self) -> Self {
        Self {
            storages: self
                .storages
                .iter()
                .filter_map(|(k, v)| v.clone_for_snapshot_box().map(|s| (*k, s)))
                .collect(),
            dirty: DirtySet::default(),
        }
    }

    pub fn freeze_visible(&self) -> FrozenStorage {
        FrozenStorage {
            storages: self
                .storages
                .iter()
                .filter_map(|(k, v)| v.freeze_box().map(|frozen| (*k, frozen)))
                .collect(),
        }
    }

    pub fn freeze_visible_overlay(
        &self,
        stable: &Arc<FrozenStorage>,
        dirty: &DirtySet,
    ) -> Arc<FrozenStorage> {
        if dirty.is_empty() {
            return Arc::clone(stable);
        }

        let mut storages = stable.storages.clone();
        for type_id in dirty.iter() {
            match self
                .storages
                .get(type_id)
                .and_then(|storage| storage.freeze_box())
            {
                Some(frozen) => {
                    storages.insert(*type_id, frozen);
                }
                None => {
                    storages.remove(type_id);
                }
            }
        }

        Arc::new(FrozenStorage { storages })
    }

    pub fn contains_component<T: Component>(&self, id: EntityId) -> bool {
        self.get_storage::<T>().is_some_and(|s| s.contains(id))
    }

    pub fn dirty_visible_types(&self) -> &DirtySet {
        &self.dirty
    }

    pub fn clear_dirty_visible(&mut self) {
        self.dirty.clear();
    }
}

impl Default for Storage {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, PartialEq, Debug)]
    struct Pos {
        x: f64,
        y: f64,
    }

    impl Component for Pos {}

    fn make_id(idx: u32) -> EntityId {
        EntityId::new(0, 0, idx)
    }

    #[test]
    fn test_component_storage_insert_get() {
        let mut s = ComponentStorage::<Pos>::new();
        let id = make_id(1);
        s.insert(id, Pos { x: 1.0, y: 2.0 });

        assert!(s.contains(id));
        assert_eq!(s.get(id), Some(&Pos { x: 1.0, y: 2.0 }));
        assert_eq!(s.len(), 1);
    }

    #[test]
    fn test_component_storage_remove() {
        let mut s = ComponentStorage::<Pos>::new();
        let id1 = make_id(1);
        let id2 = make_id(2);

        s.insert(id1, Pos { x: 1.0, y: 0.0 });
        s.insert(id2, Pos { x: 2.0, y: 0.0 });

        s.remove(id1);
        assert!(!s.contains(id1));
        assert!(s.contains(id2));
        assert_eq!(s.len(), 1);
    }

    #[test]
    fn test_component_storage_rejects_stale_generation() {
        let mut s = ComponentStorage::<Pos>::new();
        let old = EntityId::new(0, 0, 1);
        let new = EntityId::new(0, 1, 1);

        s.insert(old, Pos { x: 1.0, y: 0.0 });
        s.remove(old);
        s.insert(new, Pos { x: 2.0, y: 0.0 });

        assert_eq!(s.get(old), None);
        assert!(!s.contains(old));
        assert_eq!(s.get(new), Some(&Pos { x: 2.0, y: 0.0 }));

        s.remove(old);
        assert_eq!(s.get(new), Some(&Pos { x: 2.0, y: 0.0 }));
    }

    #[test]
    fn test_storage_and_snapshot_reject_stale_generation() {
        let mut storage = Storage::new();
        let old = EntityId::new(0, 0, 3);
        let new = EntityId::new(0, 1, 3);

        storage.insert(old, Pos { x: 1.0, y: 0.0 });
        storage.remove_entity(old);
        storage.insert(new, Pos { x: 2.0, y: 0.0 });

        assert_eq!(storage.get::<Pos>(old), None);
        assert_eq!(storage.get::<Pos>(new), Some(&Pos { x: 2.0, y: 0.0 }));

        let frozen = storage.freeze_visible();
        assert_eq!(frozen.get::<Pos>(old), None);
        assert_eq!(frozen.get::<Pos>(new), Some(&Pos { x: 2.0, y: 0.0 }));
    }

    #[test]
    fn test_storage_remove_entities_removes_batch_and_rejects_stale_generation() {
        let mut storage = Storage::new();
        let first = EntityId::new(0, 0, 1);
        let second = EntityId::new(0, 0, 2);
        let stale = EntityId::new(0, 0, 3);
        let current = EntityId::new(0, 1, 3);

        storage.insert(first, Pos { x: 1.0, y: 0.0 });
        storage.insert(second, Pos { x: 2.0, y: 0.0 });
        storage.insert(current, Pos { x: 3.0, y: 0.0 });
        storage.clear_dirty_visible();

        storage.remove_entities(&[first, second, stale]);

        assert_eq!(storage.get::<Pos>(first), None);
        assert_eq!(storage.get::<Pos>(second), None);
        assert_eq!(storage.get::<Pos>(current), Some(&Pos { x: 3.0, y: 0.0 }));
        assert!(storage
            .dirty_visible_types()
            .iter()
            .any(|id| *id == TypeId::of::<Pos>()));
    }

    #[test]
    fn test_world_storage() {
        let mut storage = Storage::new();
        let id = make_id(5);

        storage.insert(id, Pos { x: 3.0, y: 4.0 });
        assert_eq!(storage.get::<Pos>(id), Some(&Pos { x: 3.0, y: 4.0 }));

        storage.get_mut::<Pos>(id).unwrap().x = 99.0;
        assert_eq!(storage.get::<Pos>(id).unwrap().x, 99.0);

        storage.remove_component::<Pos>(id);
        assert_eq!(storage.get::<Pos>(id), None);
    }

    #[test]
    fn test_world_storage_clone() {
        let mut storage = Storage::new();
        let id = make_id(1);
        storage.insert(id, Pos { x: 1.0, y: 2.0 });

        let cloned = storage.clone_all();
        assert_eq!(cloned.get::<Pos>(id), Some(&Pos { x: 1.0, y: 2.0 }));
    }

    #[test]
    fn test_storage_freeze_skips_belief_and_keeps_visible_components() {
        #[derive(Clone)]
        struct BeliefOnly;
        crate::belief!(BeliefOnly);

        let mut storage = Storage::new();
        let id = make_id(1);
        storage.insert(id, Pos { x: 1.0, y: 2.0 });
        storage.insert(id, BeliefOnly);

        let frozen = storage.freeze_visible();

        assert!(frozen.storages.contains_key(&TypeId::of::<Pos>()));
        assert!(!frozen.storages.contains_key(&TypeId::of::<BeliefOnly>()));
        assert_eq!(frozen.get::<Pos>(id), Some(&Pos { x: 1.0, y: 2.0 }));
    }

    #[test]
    fn test_storage_get_pair_mut_reads_two_distinct_components() {
        #[derive(Clone, Debug, PartialEq)]
        struct Vel {
            v: f64,
        }

        impl Component for Vel {}

        let mut storage = Storage::new();
        let id = make_id(7);
        storage.insert(id, Pos { x: 1.0, y: 2.0 });
        storage.insert(id, Vel { v: 3.0 });

        let (pos, vel) = storage.get_pair_mut::<Pos, Vel>(id).unwrap();
        pos.x = 9.0;
        vel.v = 8.0;

        assert_eq!(storage.get::<Pos>(id).unwrap().x, 9.0);
        assert_eq!(storage.get::<Vel>(id).unwrap().v, 8.0);
    }

    #[test]
    fn test_storage_get_pair_mut_rejects_same_component_type() {
        let mut storage = Storage::new();
        let id = make_id(9);
        storage.insert(id, Pos { x: 1.0, y: 2.0 });

        assert!(storage.get_pair_mut::<Pos, Pos>(id).is_none());
    }

    #[test]
    fn test_storage_freeze_visible_overlay_reuses_clean_types_and_refreshes_dirty_types() {
        #[derive(Clone, Debug, PartialEq)]
        struct Vel {
            v: f64,
        }

        impl Component for Vel {}

        let mut storage = Storage::new();
        let id = make_id(11);
        storage.insert(id, Pos { x: 1.0, y: 2.0 });
        storage.insert(id, Vel { v: 3.0 });

        let stable = Arc::new(storage.freeze_visible());
        storage.clear_dirty_visible();

        let stable_pos = stable.storages.get(&TypeId::of::<Pos>()).unwrap().clone();
        let stable_vel = stable.storages.get(&TypeId::of::<Vel>()).unwrap().clone();

        storage.get_mut::<Pos>(id).unwrap().x = 9.0;
        let dirty = storage.dirty_visible_types().clone();

        let overlay = storage.freeze_visible_overlay(&stable, &dirty);
        let overlay_pos = overlay.storages.get(&TypeId::of::<Pos>()).unwrap().clone();
        let overlay_vel = overlay.storages.get(&TypeId::of::<Vel>()).unwrap().clone();

        assert!(!Arc::ptr_eq(&stable_pos, &overlay_pos));
        assert!(Arc::ptr_eq(&stable_vel, &overlay_vel));
        assert_eq!(overlay.get::<Pos>(id).unwrap().x, 9.0);
        assert_eq!(overlay.get::<Vel>(id).unwrap().v, 3.0);
    }
}
