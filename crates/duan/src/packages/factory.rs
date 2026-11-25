use std::collections::BTreeMap;

use crate::runtime::{World, WorldBuilder};
use crate::scenario::Value;

use crate::packages::{ItemId, PackageError, PackageResult};

pub trait ScenarioComponent: Sized {
    fn item_id() -> &'static str;

    fn decode(value: &Value) -> Result<Self, PackageError>;
}

pub trait EntityFactory {
    fn item_id(&self) -> &'static str;

    fn describe(&self) -> String;

    fn spawn(&self, world: &mut World, components: &BTreeMap<String, Value>) -> PackageResult<()>;
}

pub trait DomainFactory {
    fn item_id(&self) -> &'static str;

    fn describe(&self) -> String;

    fn install(
        &self,
        builder: WorldBuilder,
        options: &BTreeMap<String, Value>,
    ) -> PackageResult<WorldBuilder>;
}

pub trait ReactionFactory {
    fn item_id(&self) -> &'static str;

    fn describe(&self) -> String;

    fn install(
        &self,
        builder: WorldBuilder,
        options: &BTreeMap<String, Value>,
    ) -> PackageResult<WorldBuilder>;
}

pub trait ObserverFactory {
    fn item_id(&self) -> &'static str;

    fn describe(&self) -> String;

    fn install(
        &self,
        builder: WorldBuilder,
        options: &BTreeMap<String, Value>,
    ) -> PackageResult<WorldBuilder>;
}

#[derive(Default)]
pub struct FactoryRegistry {
    domains: BTreeMap<ItemId, Box<dyn DomainFactory>>,
    entities: BTreeMap<ItemId, Box<dyn EntityFactory>>,
    observers: BTreeMap<ItemId, Box<dyn ObserverFactory>>,
    reactions: BTreeMap<ItemId, Box<dyn ReactionFactory>>,
}

impl FactoryRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_domain(mut self, factory: impl DomainFactory + 'static) -> PackageResult<Self> {
        self.register_domain(factory)?;
        Ok(self)
    }

    pub fn with_entity(mut self, factory: impl EntityFactory + 'static) -> PackageResult<Self> {
        self.register_entity(factory)?;
        Ok(self)
    }

    pub fn with_observer(mut self, factory: impl ObserverFactory + 'static) -> PackageResult<Self> {
        self.register_observer(factory)?;
        Ok(self)
    }

    pub fn with_reaction(mut self, factory: impl ReactionFactory + 'static) -> PackageResult<Self> {
        self.register_reaction(factory)?;
        Ok(self)
    }

    pub fn register_domain(&mut self, factory: impl DomainFactory + 'static) -> PackageResult<()> {
        let item_id = ItemId::new(factory.item_id().to_owned())?;
        insert_factory(&mut self.domains, item_id, Box::new(factory))
    }

    pub fn register_entity(&mut self, factory: impl EntityFactory + 'static) -> PackageResult<()> {
        let item_id = ItemId::new(factory.item_id().to_owned())?;
        insert_factory(&mut self.entities, item_id, Box::new(factory))
    }

    pub fn register_observer(
        &mut self,
        factory: impl ObserverFactory + 'static,
    ) -> PackageResult<()> {
        let item_id = ItemId::new(factory.item_id().to_owned())?;
        insert_factory(&mut self.observers, item_id, Box::new(factory))
    }

    pub fn register_reaction(
        &mut self,
        factory: impl ReactionFactory + 'static,
    ) -> PackageResult<()> {
        let item_id = ItemId::new(factory.item_id().to_owned())?;
        insert_factory(&mut self.reactions, item_id, Box::new(factory))
    }

    pub fn domain(&self, item_id: &ItemId) -> Option<&dyn DomainFactory> {
        self.domains.get(item_id).map(Box::as_ref)
    }

    pub fn entity(&self, item_id: &ItemId) -> Option<&dyn EntityFactory> {
        self.entities.get(item_id).map(Box::as_ref)
    }

    pub fn observer(&self, item_id: &ItemId) -> Option<&dyn ObserverFactory> {
        self.observers.get(item_id).map(Box::as_ref)
    }

    pub fn reaction(&self, item_id: &ItemId) -> Option<&dyn ReactionFactory> {
        self.reactions.get(item_id).map(Box::as_ref)
    }
}

fn insert_factory<T>(
    factories: &mut BTreeMap<ItemId, Box<T>>,
    item_id: ItemId,
    factory: Box<T>,
) -> PackageResult<()>
where
    T: ?Sized,
{
    if factories.contains_key(&item_id) {
        return Err(PackageError::DuplicateFactory(item_id));
    }

    factories.insert(item_id, factory);
    Ok(())
}
