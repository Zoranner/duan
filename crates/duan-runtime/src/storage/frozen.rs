use crate::entity::id::EntityId;
use crate::Component;
use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::Arc;

pub trait AnyFrozenStorage: Send + Sync {
    fn as_any(&self) -> &dyn Any;
}

pub struct FrozenComponentStorage<T: Component> {
    pub dense: Arc<Vec<T>>,
    pub dense_ids: Arc<Vec<EntityId>>,
    pub sparse: Arc<Vec<Option<u32>>>,
}

impl<T: Component> AnyFrozenStorage for FrozenComponentStorage<T> {
    fn as_any(&self) -> &dyn Any {
        self
    }
}

#[derive(Default)]
pub struct FrozenStorage {
    pub storages: HashMap<TypeId, Arc<dyn AnyFrozenStorage>>,
}

pub struct FrozenIter<'a, T: Component> {
    ids: std::slice::Iter<'a, EntityId>,
    values: std::slice::Iter<'a, T>,
}

impl<'a, T: Component> Iterator for FrozenIter<'a, T> {
    type Item = (EntityId, &'a T);

    fn next(&mut self) -> Option<Self::Item> {
        let id = self.ids.next().copied()?;
        let value = self.values.next()?;
        Some((id, value))
    }
}

impl FrozenStorage {
    fn get_storage<T: Component>(&self) -> Option<&FrozenComponentStorage<T>> {
        self.storages
            .get(&TypeId::of::<T>())?
            .as_ref()
            .as_any()
            .downcast_ref::<FrozenComponentStorage<T>>()
    }

    pub fn get<T: Component>(&self, id: EntityId) -> Option<&T> {
        let storage = self.get_storage::<T>()?;
        let idx = id.local_index() as usize;
        let slot = storage.sparse.get(idx)?.as_ref().copied()?;
        if storage.dense_ids[slot as usize] != id {
            return None;
        }
        storage.dense.get(slot as usize)
    }

    pub fn iter<T: Component>(&self) -> FrozenIter<'_, T> {
        if let Some(storage) = self.get_storage::<T>() {
            FrozenIter {
                ids: storage.dense_ids.iter(),
                values: storage.dense.iter(),
            }
        } else {
            FrozenIter {
                ids: (&[] as &[EntityId]).iter(),
                values: (&[] as &[T]).iter(),
            }
        }
    }

    pub fn contains<T: Component>(&self, id: EntityId) -> bool {
        self.get::<T>(id).is_some()
    }
}
