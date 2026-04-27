use std::any::TypeId;
use std::collections::HashSet;

#[derive(Clone, Default, Debug)]
pub struct DirtySet {
    visible: HashSet<TypeId>,
}

impl DirtySet {
    pub fn mark_visible(&mut self, type_id: TypeId) {
        self.visible.insert(type_id);
    }

    pub fn is_empty(&self) -> bool {
        self.visible.is_empty()
    }

    pub fn contains(&self, type_id: &TypeId) -> bool {
        self.visible.contains(type_id)
    }

    pub fn iter(&self) -> impl Iterator<Item = &TypeId> {
        self.visible.iter()
    }

    pub fn clear(&mut self) {
        self.visible.clear();
    }

    pub fn drain(&mut self) -> HashSet<TypeId> {
        std::mem::take(&mut self.visible)
    }
}
