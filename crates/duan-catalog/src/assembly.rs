use duan_scenario::Manifest;

use crate::{
    FactoryRegistry, ItemId, PackageError, PackageItem, PackageItemKind, PackageResult, Registry,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssemblyPlan {
    steps: Vec<AssemblyStep>,
    factory_bindings: Vec<AssemblyFactoryBinding>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AssemblyStep {
    InstallDomain {
        item_id: ItemId,
    },
    InstallReaction {
        item_id: ItemId,
    },
    BuildWorld,
    SpawnEntity {
        entity_id: String,
        item_id: ItemId,
    },
    ApplyComponentOverride {
        entity_id: String,
        component_id: ItemId,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssemblyFactoryBinding {
    pub location: String,
    pub item_id: ItemId,
    pub kind: AssemblyFactoryKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AssemblyFactoryKind {
    Domain,
    Entity,
    Observer,
    Reaction,
}

impl AssemblyPlan {
    pub fn from_manifest(manifest: &Manifest, registry: &Registry) -> PackageResult<Self> {
        let mut steps = Vec::new();

        for (index, domain) in manifest.domains.iter().enumerate() {
            let item_id = expect_item(
                registry,
                &domain.type_id,
                format!("domains[{index}].type"),
                PackageItem::is_domain,
                "domain",
            )?;
            steps.push(AssemblyStep::InstallDomain { item_id });
        }

        for (index, reaction) in manifest.reactions.iter().enumerate() {
            let item_id = expect_item(
                registry,
                &reaction.type_id,
                format!("reactions[{index}].type"),
                PackageItem::is_reaction,
                "reaction",
            )?;
            steps.push(AssemblyStep::InstallReaction { item_id });
        }

        steps.push(AssemblyStep::BuildWorld);

        for (entity_index, entity) in manifest.entities.iter().enumerate() {
            let entity_type = expect_item(
                registry,
                &entity.type_id,
                format!("entities[{entity_index}].type"),
                PackageItem::is_entity,
                "entity",
            )?;
            let entity_item = registry
                .item(&entity_type)
                .expect("entity item was checked");
            let PackageItemKind::Entity(descriptor) = entity_item.kind() else {
                unreachable!("entity item kind was checked")
            };

            for component_id in entity.components.keys() {
                let component_id = ItemId::new(component_id.clone())?;
                if registry.item(&component_id).is_none() {
                    return Err(PackageError::MissingItem {
                        location: format!("entities[{entity_index}].components"),
                        item_id: component_id,
                    });
                }
                if !descriptor.components().contains(&component_id) {
                    return Err(PackageError::UnsupportedComponentOverride {
                        entity_id: entity.id.clone(),
                        entity_type: entity_type.clone(),
                        component_id,
                    });
                }
            }

            steps.push(AssemblyStep::SpawnEntity {
                entity_id: entity.id.clone(),
                item_id: entity_type,
            });

            for component_id in entity.components.keys() {
                steps.push(AssemblyStep::ApplyComponentOverride {
                    entity_id: entity.id.clone(),
                    component_id: ItemId::new(component_id.clone())?,
                });
            }
        }

        Ok(Self {
            steps,
            factory_bindings: Vec::new(),
        })
    }

    pub fn from_manifest_for_execution(
        manifest: &Manifest,
        registry: &Registry,
        factories: &FactoryRegistry,
    ) -> PackageResult<Self> {
        let mut plan = Self::from_manifest(manifest, registry)?;

        for (index, domain) in manifest.domains.iter().enumerate() {
            let factory_id = configured_or_type_id(domain.factory.as_deref(), &domain.type_id)?;
            let location = format!("domains[{index}].factory");
            if factories.domain(&factory_id).is_none() {
                return Err(PackageError::MissingFactory {
                    location,
                    item_id: factory_id,
                    expected_kind: "domain",
                });
            }
            plan.factory_bindings.push(AssemblyFactoryBinding {
                location,
                item_id: factory_id,
                kind: AssemblyFactoryKind::Domain,
            });
        }

        for (index, entity) in manifest.entities.iter().enumerate() {
            let factory_id = ItemId::new(entity.type_id.clone())?;
            let location = format!("entities[{index}].type");
            if factories.entity(&factory_id).is_none() {
                return Err(PackageError::MissingFactory {
                    location,
                    item_id: factory_id,
                    expected_kind: "entity",
                });
            }
            plan.factory_bindings.push(AssemblyFactoryBinding {
                location,
                item_id: factory_id,
                kind: AssemblyFactoryKind::Entity,
            });
        }

        for (index, reaction) in manifest.reactions.iter().enumerate() {
            let factory_id = configured_or_type_id(reaction.factory.as_deref(), &reaction.type_id)?;
            let location = format!("reactions[{index}].factory");
            if factories.reaction(&factory_id).is_none() {
                return Err(PackageError::MissingFactory {
                    location,
                    item_id: factory_id,
                    expected_kind: "reaction",
                });
            }
            plan.factory_bindings.push(AssemblyFactoryBinding {
                location,
                item_id: factory_id,
                kind: AssemblyFactoryKind::Reaction,
            });
        }

        Ok(plan)
    }

    pub fn steps(&self) -> &[AssemblyStep] {
        &self.steps
    }

    pub fn factory_bindings(&self) -> &[AssemblyFactoryBinding] {
        &self.factory_bindings
    }
}

fn expect_item(
    registry: &Registry,
    raw_id: &str,
    location: String,
    predicate: fn(&PackageItem) -> bool,
    expected_kind: &'static str,
) -> PackageResult<ItemId> {
    let item_id = ItemId::new(raw_id.to_owned())?;
    let Some(item) = registry.item(&item_id) else {
        return Err(PackageError::MissingItem { location, item_id });
    };
    if !predicate(item) {
        return Err(PackageError::UnexpectedItemKind {
            location,
            item_id,
            expected_kind,
        });
    }

    Ok(item_id)
}

fn configured_or_type_id(configured: Option<&str>, type_id: &str) -> PackageResult<ItemId> {
    let Some(configured) = configured else {
        return ItemId::new(type_id.to_owned());
    };
    if configured.contains('/') {
        return ItemId::new(configured.to_owned());
    }

    let Some((package_id, _local_name)) = type_id.split_once('/') else {
        return ItemId::new(configured.to_owned());
    };
    ItemId::new(format!("{package_id}/{configured}"))
}
