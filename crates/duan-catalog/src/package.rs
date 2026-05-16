use serde::{Deserialize, Serialize};

use crate::{ItemId, PackageId, Schema, VersionReqText};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageDependency {
    package_id: PackageId,
    version: VersionReqText,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Package {
    id: PackageId,
    version: String,
    dependencies: Vec<PackageDependency>,
    items: Vec<PackageItem>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PackageItem {
    package_id: PackageId,
    descriptor: PackageItemKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum PackageItemKind {
    Component(ComponentDescriptor),
    Entity(EntityDescriptor),
    Domain(RegistrationDescriptor),
    Event(EventDescriptor),
    Reaction(RegistrationDescriptor),
    Observer(RegistrationDescriptor),
}

pub trait CatalogItem {
    const ITEM_ID: &'static str;

    fn catalog_item() -> PackageItemKind;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ComponentDescriptor {
    id: ItemId,
    schema: Schema,
    display: Option<ItemDisplayMetadata>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntityDescriptor {
    id: ItemId,
    components: Vec<ItemId>,
    display: Option<ItemDisplayMetadata>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RegistrationDescriptor {
    id: ItemId,
    #[serde(default)]
    dependencies: Vec<ItemId>,
    #[serde(default)]
    reads: Vec<ItemId>,
    #[serde(default)]
    writes: Vec<ItemId>,
    #[serde(default)]
    after: Vec<ItemId>,
    #[serde(default)]
    event: Option<ItemId>,
    #[serde(default)]
    display: Option<ItemDisplayMetadata>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventDescriptor {
    id: ItemId,
    display: Option<ItemDisplayMetadata>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemDisplayMetadata {
    label: Option<String>,
    description: Option<String>,
    display_name: Option<String>,
}

#[derive(Clone, Copy)]
pub struct PackageItemRegistration {
    package_id: &'static str,
    item: fn() -> PackageItemKind,
}

#[derive(Clone, Debug)]
pub struct PackageBuilder {
    id: PackageId,
    version: String,
    dependencies: Vec<PackageDependency>,
    items: Vec<PackageItemKind>,
}

impl Package {
    pub fn builder(id: PackageId) -> PackageBuilder {
        PackageBuilder {
            id,
            version: "0.1.0".to_owned(),
            dependencies: Vec::new(),
            items: Vec::new(),
        }
    }

    pub fn id(&self) -> &PackageId {
        &self.id
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn dependencies(&self) -> &[PackageDependency] {
        &self.dependencies
    }

    pub fn items(&self) -> &[PackageItem] {
        &self.items
    }

    pub fn collect(package_id: &str) -> Self {
        let package_id = PackageId::new(package_id).expect("valid package id");
        let mut items: Vec<_> = inventory::iter::<PackageItemRegistration>
            .into_iter()
            .filter(|registration| registration.package_id == package_id.as_str())
            .map(PackageItemRegistration::item)
            .collect();

        items.sort_by(|left, right| left.id().as_str().cmp(right.id().as_str()));

        Package::builder(package_id).items(items).build()
    }
}

impl PackageBuilder {
    pub fn version(mut self, version: impl Into<String>) -> Self {
        self.version = version.into();
        self
    }

    pub fn dependency(mut self, dependency: PackageDependency) -> Self {
        self.dependencies.push(dependency);
        self
    }

    pub fn component(mut self, descriptor: ComponentDescriptor) -> Self {
        self.items.push(PackageItemKind::Component(descriptor));
        self
    }

    pub fn item(mut self, item: PackageItemKind) -> Self {
        self.items.push(item);
        self
    }

    pub fn items(mut self, items: impl IntoIterator<Item = PackageItemKind>) -> Self {
        self.items.extend(items);
        self
    }

    pub fn entity(mut self, descriptor: EntityDescriptor) -> Self {
        self.items.push(PackageItemKind::Entity(descriptor));
        self
    }

    pub fn domain(mut self, descriptor: impl Into<RegistrationDescriptor>) -> Self {
        self.items.push(PackageItemKind::Domain(descriptor.into()));
        self
    }

    pub fn event(mut self, descriptor: impl Into<EventDescriptor>) -> Self {
        self.items.push(PackageItemKind::Event(descriptor.into()));
        self
    }

    pub fn reaction(mut self, descriptor: impl Into<RegistrationDescriptor>) -> Self {
        self.items
            .push(PackageItemKind::Reaction(descriptor.into()));
        self
    }

    pub fn observer(mut self, descriptor: impl Into<RegistrationDescriptor>) -> Self {
        self.items
            .push(PackageItemKind::Observer(descriptor.into()));
        self
    }

    pub fn build(self) -> Package {
        let package_id = self.id;
        let items = self
            .items
            .into_iter()
            .map(|descriptor| PackageItem {
                package_id: package_id.clone(),
                descriptor,
            })
            .collect();

        Package {
            id: package_id,
            version: self.version,
            dependencies: self.dependencies,
            items,
        }
    }
}

impl PackageDependency {
    pub fn new(package_id: PackageId, version: VersionReqText) -> Self {
        Self {
            package_id,
            version,
        }
    }

    pub fn package_id(&self) -> &PackageId {
        &self.package_id
    }

    pub fn version(&self) -> &VersionReqText {
        &self.version
    }
}

impl PackageItem {
    pub fn package_id(&self) -> &PackageId {
        &self.package_id
    }

    pub fn id(&self) -> &ItemId {
        self.descriptor.id()
    }

    pub fn kind(&self) -> &PackageItemKind {
        &self.descriptor
    }

    pub fn is_component(&self) -> bool {
        matches!(self.descriptor, PackageItemKind::Component(_))
    }

    pub fn is_entity(&self) -> bool {
        matches!(self.descriptor, PackageItemKind::Entity(_))
    }

    pub fn is_domain(&self) -> bool {
        matches!(self.descriptor, PackageItemKind::Domain(_))
    }

    pub fn is_event(&self) -> bool {
        matches!(self.descriptor, PackageItemKind::Event(_))
    }

    pub fn is_reaction(&self) -> bool {
        matches!(self.descriptor, PackageItemKind::Reaction(_))
    }

    pub fn is_observer(&self) -> bool {
        matches!(self.descriptor, PackageItemKind::Observer(_))
    }

    pub fn component(&self) -> Option<&ComponentDescriptor> {
        match &self.descriptor {
            PackageItemKind::Component(descriptor) => Some(descriptor),
            _ => None,
        }
    }

    pub fn registration(&self) -> Option<&RegistrationDescriptor> {
        self.descriptor.registration()
    }
}

impl PackageItemKind {
    pub fn component(descriptor: ComponentDescriptor) -> Self {
        Self::Component(descriptor)
    }

    pub fn entity(descriptor: EntityDescriptor) -> Self {
        Self::Entity(descriptor)
    }

    pub fn domain(descriptor: impl Into<RegistrationDescriptor>) -> Self {
        Self::Domain(descriptor.into())
    }

    pub fn event(descriptor: impl Into<EventDescriptor>) -> Self {
        Self::Event(descriptor.into())
    }

    pub fn reaction(descriptor: impl Into<RegistrationDescriptor>) -> Self {
        Self::Reaction(descriptor.into())
    }

    pub fn observer(descriptor: impl Into<RegistrationDescriptor>) -> Self {
        Self::Observer(descriptor.into())
    }

    pub fn id(&self) -> &ItemId {
        match self {
            Self::Component(descriptor) => descriptor.id(),
            Self::Entity(descriptor) => descriptor.id(),
            Self::Domain(descriptor) | Self::Reaction(descriptor) | Self::Observer(descriptor) => {
                descriptor.id()
            }
            Self::Event(descriptor) => descriptor.id(),
        }
    }

    pub fn registration(&self) -> Option<&RegistrationDescriptor> {
        match self {
            Self::Domain(descriptor) | Self::Reaction(descriptor) | Self::Observer(descriptor) => {
                Some(descriptor)
            }
            _ => None,
        }
    }
}

impl ComponentDescriptor {
    pub fn new(id: ItemId, schema: Schema) -> Self {
        Self {
            id,
            schema,
            display: None,
        }
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.display_mut().label = Some(label.into());
        self
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.display_mut().description = Some(description.into());
        self
    }

    pub fn display_name(mut self, display_name: impl Into<String>) -> Self {
        self.display_mut().display_name = Some(display_name.into());
        self
    }

    pub fn id(&self) -> &ItemId {
        &self.id
    }

    pub fn schema(&self) -> &Schema {
        &self.schema
    }

    pub fn display_metadata(&self) -> Option<&ItemDisplayMetadata> {
        self.display.as_ref()
    }

    pub fn label_text(&self) -> Option<&str> {
        self.display
            .as_ref()
            .and_then(ItemDisplayMetadata::label_text)
    }

    pub fn description_value(&self) -> Option<&str> {
        self.display
            .as_ref()
            .and_then(ItemDisplayMetadata::description_value)
    }

    pub fn display_name_value(&self) -> Option<&str> {
        self.display
            .as_ref()
            .and_then(ItemDisplayMetadata::display_name_value)
    }

    fn display_mut(&mut self) -> &mut ItemDisplayMetadata {
        self.display.get_or_insert_with(ItemDisplayMetadata::new)
    }
}

impl EntityDescriptor {
    pub fn new(id: ItemId) -> Self {
        Self {
            id,
            components: Vec::new(),
            display: None,
        }
    }

    pub fn component(mut self, id: ItemId) -> Self {
        self.components.push(id);
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.display_mut().label = Some(label.into());
        self
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.display_mut().description = Some(description.into());
        self
    }

    pub fn display_name(mut self, display_name: impl Into<String>) -> Self {
        self.display_mut().display_name = Some(display_name.into());
        self
    }

    pub fn id(&self) -> &ItemId {
        &self.id
    }

    pub fn components(&self) -> &[ItemId] {
        &self.components
    }

    pub fn display_metadata(&self) -> Option<&ItemDisplayMetadata> {
        self.display.as_ref()
    }

    pub fn label_text(&self) -> Option<&str> {
        self.display
            .as_ref()
            .and_then(ItemDisplayMetadata::label_text)
    }

    pub fn description_value(&self) -> Option<&str> {
        self.display
            .as_ref()
            .and_then(ItemDisplayMetadata::description_value)
    }

    pub fn display_name_value(&self) -> Option<&str> {
        self.display
            .as_ref()
            .and_then(ItemDisplayMetadata::display_name_value)
    }

    fn display_mut(&mut self) -> &mut ItemDisplayMetadata {
        self.display.get_or_insert_with(ItemDisplayMetadata::new)
    }
}

impl RegistrationDescriptor {
    pub fn new(id: ItemId) -> Self {
        Self {
            id,
            dependencies: Vec::new(),
            reads: Vec::new(),
            writes: Vec::new(),
            after: Vec::new(),
            event: None,
            display: None,
        }
    }

    pub fn dependency(mut self, id: ItemId) -> Self {
        self.push_dependency(id);
        self
    }

    pub fn read(mut self, id: ItemId) -> Self {
        self.reads.push(id);
        self
    }

    pub fn write(mut self, id: ItemId) -> Self {
        self.writes.push(id);
        self
    }

    pub fn after_dependency(mut self, id: ItemId) -> Self {
        self.after.push(id.clone());
        self.push_dependency(id);
        self
    }

    pub fn event_binding(mut self, id: ItemId) -> Self {
        self.event = Some(id.clone());
        self.push_dependency(id);
        self
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.display_mut().label = Some(label.into());
        self
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.display_mut().description = Some(description.into());
        self
    }

    pub fn display_name(mut self, display_name: impl Into<String>) -> Self {
        self.display_mut().display_name = Some(display_name.into());
        self
    }

    pub fn id(&self) -> &ItemId {
        &self.id
    }

    pub fn dependencies(&self) -> &[ItemId] {
        &self.dependencies
    }

    pub fn reads(&self) -> &[ItemId] {
        &self.reads
    }

    pub fn writes(&self) -> &[ItemId] {
        &self.writes
    }

    pub fn after(&self) -> &[ItemId] {
        &self.after
    }

    pub fn event(&self) -> Option<&ItemId> {
        self.event.as_ref()
    }

    pub fn display_metadata(&self) -> Option<&ItemDisplayMetadata> {
        self.display.as_ref()
    }

    pub fn label_text(&self) -> Option<&str> {
        self.display
            .as_ref()
            .and_then(ItemDisplayMetadata::label_text)
    }

    pub fn description_value(&self) -> Option<&str> {
        self.display
            .as_ref()
            .and_then(ItemDisplayMetadata::description_value)
    }

    pub fn display_name_value(&self) -> Option<&str> {
        self.display
            .as_ref()
            .and_then(ItemDisplayMetadata::display_name_value)
    }

    fn display_mut(&mut self) -> &mut ItemDisplayMetadata {
        self.display.get_or_insert_with(ItemDisplayMetadata::new)
    }

    fn push_dependency(&mut self, id: ItemId) {
        if !self.dependencies.contains(&id) {
            self.dependencies.push(id);
        }
    }
}

impl EventDescriptor {
    pub fn new(id: ItemId) -> Self {
        Self { id, display: None }
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.display_mut().label = Some(label.into());
        self
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.display_mut().description = Some(description.into());
        self
    }

    pub fn display_name(mut self, display_name: impl Into<String>) -> Self {
        self.display_mut().display_name = Some(display_name.into());
        self
    }

    pub fn id(&self) -> &ItemId {
        &self.id
    }

    pub fn display_metadata(&self) -> Option<&ItemDisplayMetadata> {
        self.display.as_ref()
    }

    pub fn label_text(&self) -> Option<&str> {
        self.display
            .as_ref()
            .and_then(ItemDisplayMetadata::label_text)
    }

    pub fn description_value(&self) -> Option<&str> {
        self.display
            .as_ref()
            .and_then(ItemDisplayMetadata::description_value)
    }

    pub fn display_name_value(&self) -> Option<&str> {
        self.display
            .as_ref()
            .and_then(ItemDisplayMetadata::display_name_value)
    }

    fn display_mut(&mut self) -> &mut ItemDisplayMetadata {
        self.display.get_or_insert_with(ItemDisplayMetadata::new)
    }
}

impl ItemDisplayMetadata {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn description(mut self, description: impl Into<String>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn display_name(mut self, display_name: impl Into<String>) -> Self {
        self.display_name = Some(display_name.into());
        self
    }

    pub fn label_text(&self) -> Option<&str> {
        self.label.as_deref()
    }

    pub fn description_value(&self) -> Option<&str> {
        self.description.as_deref()
    }

    pub fn display_name_value(&self) -> Option<&str> {
        self.display_name.as_deref()
    }
}

impl PackageItemRegistration {
    pub const fn new(package_id: &'static str, item: fn() -> PackageItemKind) -> Self {
        Self { package_id, item }
    }

    pub fn package_id(&self) -> &'static str {
        self.package_id
    }

    pub fn item(&self) -> PackageItemKind {
        (self.item)()
    }
}

impl From<ItemId> for RegistrationDescriptor {
    fn from(id: ItemId) -> Self {
        Self::new(id)
    }
}

impl From<ItemId> for EventDescriptor {
    fn from(id: ItemId) -> Self {
        Self::new(id)
    }
}

inventory::collect!(PackageItemRegistration);
