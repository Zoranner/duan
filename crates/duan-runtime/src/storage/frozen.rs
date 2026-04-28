use crate::entity::id::EntityId;
use crate::Component;
use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::marker::PhantomData;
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

pub enum FrozenIter2<'a, A: Component, B: Component> {
    Aligned {
        index: usize,
        ids: &'a [EntityId],
        a_values: &'a [A],
        b_values: &'a [B],
    },
    Lookup {
        base: FrozenIter<'a, A>,
        storage: &'a FrozenStorage,
        _marker: PhantomData<B>,
    },
    Empty,
}

impl<'a, A: Component, B: Component> Iterator for FrozenIter2<'a, A, B> {
    type Item = (EntityId, &'a A, &'a B);

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Self::Aligned {
                index,
                ids,
                a_values,
                b_values,
            } => {
                let id = *ids.get(*index)?;
                let a = a_values.get(*index)?;
                let b = b_values.get(*index)?;
                *index += 1;
                Some((id, a, b))
            }
            Self::Lookup {
                base,
                storage,
                _marker,
            } => {
                for (id, a) in base {
                    if let Some(b) = storage.get::<B>(id) {
                        return Some((id, a, b));
                    }
                }
                None
            }
            Self::Empty => None,
        }
    }
}

pub enum FrozenIter3<'a, A: Component, B: Component, C: Component> {
    Aligned {
        index: usize,
        ids: &'a [EntityId],
        a_values: &'a [A],
        b_values: &'a [B],
        c_values: &'a [C],
    },
    Lookup {
        base: FrozenIter<'a, A>,
        storage: &'a FrozenStorage,
        _marker: PhantomData<(B, C)>,
    },
    Empty,
}

impl<'a, A: Component, B: Component, C: Component> Iterator for FrozenIter3<'a, A, B, C> {
    type Item = (EntityId, &'a A, &'a B, &'a C);

    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Self::Aligned {
                index,
                ids,
                a_values,
                b_values,
                c_values,
            } => {
                let id = *ids.get(*index)?;
                let a = a_values.get(*index)?;
                let b = b_values.get(*index)?;
                let c = c_values.get(*index)?;
                *index += 1;
                Some((id, a, b, c))
            }
            Self::Lookup {
                base,
                storage,
                _marker,
            } => {
                for (id, a) in base {
                    let Some(b) = storage.get::<B>(id) else {
                        continue;
                    };
                    let Some(c) = storage.get::<C>(id) else {
                        continue;
                    };
                    return Some((id, a, b, c));
                }
                None
            }
            Self::Empty => None,
        }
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

    pub fn iter2<A: Component, B: Component>(&self) -> FrozenIter2<'_, A, B> {
        let Some(a_storage) = self.get_storage::<A>() else {
            return FrozenIter2::Empty;
        };
        let Some(b_storage) = self.get_storage::<B>() else {
            return FrozenIter2::Empty;
        };

        if a_storage.dense_ids.as_slice() == b_storage.dense_ids.as_slice() {
            FrozenIter2::Aligned {
                index: 0,
                ids: a_storage.dense_ids.as_slice(),
                a_values: a_storage.dense.as_slice(),
                b_values: b_storage.dense.as_slice(),
            }
        } else {
            FrozenIter2::Lookup {
                base: self.iter::<A>(),
                storage: self,
                _marker: PhantomData,
            }
        }
    }

    pub fn iter3<A: Component, B: Component, C: Component>(&self) -> FrozenIter3<'_, A, B, C> {
        let Some(a_storage) = self.get_storage::<A>() else {
            return FrozenIter3::Empty;
        };
        let Some(b_storage) = self.get_storage::<B>() else {
            return FrozenIter3::Empty;
        };
        let Some(c_storage) = self.get_storage::<C>() else {
            return FrozenIter3::Empty;
        };

        if a_storage.dense_ids.as_slice() == b_storage.dense_ids.as_slice()
            && a_storage.dense_ids.as_slice() == c_storage.dense_ids.as_slice()
        {
            FrozenIter3::Aligned {
                index: 0,
                ids: a_storage.dense_ids.as_slice(),
                a_values: a_storage.dense.as_slice(),
                b_values: b_storage.dense.as_slice(),
                c_values: c_storage.dense.as_slice(),
            }
        } else {
            FrozenIter3::Lookup {
                base: self.iter::<A>(),
                storage: self,
                _marker: PhantomData,
            }
        }
    }

    pub fn contains<T: Component>(&self, id: EntityId) -> bool {
        self.get::<T>(id).is_some()
    }
}
