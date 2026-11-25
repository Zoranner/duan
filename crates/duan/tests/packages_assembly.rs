use duan::packages::{
    AssemblyFactoryBinding, AssemblyFactoryKind, AssemblyPlan, AssemblyStep, ComponentDescriptor,
    DomainFactory, EntityDescriptor, EntityFactory, FactoryRegistry, ItemId, Package, PackageError,
    PackageId, ReactionFactory, Registry, Schema,
};
use duan::runtime::{World, WorldBuilder};
use duan::scenario::load_yaml_str;
use std::collections::BTreeMap;

fn id(value: &str) -> ItemId {
    ItemId::new(value).unwrap()
}

fn tiny_registry() -> Registry {
    let package = Package::builder(PackageId::new("tiny-motion").unwrap())
        .component(ComponentDescriptor::new(
            id("tiny-motion/position"),
            Schema::default(),
        ))
        .component(ComponentDescriptor::new(
            id("tiny-motion/velocity"),
            Schema::default(),
        ))
        .component(ComponentDescriptor::new(
            id("tiny-motion/mass"),
            Schema::default(),
        ))
        .entity(
            EntityDescriptor::new(id("tiny-motion/body"))
                .component(id("tiny-motion/position"))
                .component(id("tiny-motion/velocity")),
        )
        .domain(id("tiny-motion/kinematics"))
        .reaction(id("tiny-motion/integrate"))
        .build();

    Registry::new().install(package).unwrap()
}

fn tiny_manifest() -> duan::scenario::Manifest {
    load_yaml_str(
        r#"
scenario:
  id: tiny_demo
  package: tiny-motion

packages:
  - id: tiny-motion
    version: 0.1.0

domains:
  - type: tiny-motion/kinematics

reactions:
  - type: tiny-motion/integrate

entities:
  - id: ball
    type: tiny-motion/body
    components:
      tiny-motion/position: { x: 1.0, y: 2.0 }
"#,
    )
    .unwrap()
}

#[derive(Debug)]
struct StubDomainFactory;

impl DomainFactory for StubDomainFactory {
    fn item_id(&self) -> &'static str {
        "tiny-motion/kinematics"
    }

    fn describe(&self) -> String {
        "stub domain".to_owned()
    }

    fn install(
        &self,
        builder: WorldBuilder,
        _options: &BTreeMap<String, duan::scenario::Value>,
    ) -> duan::packages::PackageResult<WorldBuilder> {
        Ok(builder)
    }
}

#[derive(Debug)]
struct StubReactionFactory;

impl ReactionFactory for StubReactionFactory {
    fn item_id(&self) -> &'static str {
        "tiny-motion/integrate"
    }

    fn describe(&self) -> String {
        "stub reaction".to_owned()
    }

    fn install(
        &self,
        builder: WorldBuilder,
        _options: &BTreeMap<String, duan::scenario::Value>,
    ) -> duan::packages::PackageResult<WorldBuilder> {
        Ok(builder)
    }
}

#[derive(Debug)]
struct StubEntityFactory;

impl EntityFactory for StubEntityFactory {
    fn item_id(&self) -> &'static str {
        "tiny-motion/body"
    }

    fn describe(&self) -> String {
        "stub entity".to_owned()
    }

    fn spawn(
        &self,
        _world: &mut World,
        _components: &BTreeMap<String, duan::scenario::Value>,
    ) -> duan::packages::PackageResult<()> {
        Ok(())
    }
}

#[test]
fn assembly_plan_emits_ordered_steps_for_tiny_scenario() {
    let registry = tiny_registry();
    let manifest = tiny_manifest();

    let plan = AssemblyPlan::from_manifest(&manifest, &registry).unwrap();

    assert_eq!(
        plan.steps(),
        &[
            AssemblyStep::InstallDomain {
                item_id: id("tiny-motion/kinematics")
            },
            AssemblyStep::InstallReaction {
                item_id: id("tiny-motion/integrate")
            },
            AssemblyStep::BuildWorld,
            AssemblyStep::SpawnEntity {
                entity_id: "ball".to_owned(),
                item_id: id("tiny-motion/body")
            },
            AssemblyStep::ApplyComponentOverride {
                entity_id: "ball".to_owned(),
                component_id: id("tiny-motion/position")
            },
        ]
    );
}

#[test]
fn assembly_plan_reports_missing_package_item() {
    let registry = tiny_registry();
    let manifest = load_yaml_str(
        r#"
scenario:
  id: missing_demo
  package: tiny-motion

packages:
  - id: tiny-motion
    version: 0.1.0

domains:
  - type: tiny-motion/missing-domain
"#,
    )
    .unwrap();

    let error = AssemblyPlan::from_manifest(&manifest, &registry).unwrap_err();

    assert_eq!(
        error,
        PackageError::MissingItem {
            location: "domains[0].type".to_owned(),
            item_id: id("tiny-motion/missing-domain"),
        }
    );
}

#[test]
fn assembly_plan_rejects_component_override_not_supported_by_entity_descriptor() {
    let registry = tiny_registry();
    let manifest = load_yaml_str(
        r#"
scenario:
  id: unsupported_override_demo
  package: tiny-motion

packages:
  - id: tiny-motion
    version: 0.1.0

entities:
  - id: ball
    type: tiny-motion/body
    components:
      tiny-motion/mass: 3.0
"#,
    )
    .unwrap();

    let error = AssemblyPlan::from_manifest(&manifest, &registry).unwrap_err();

    assert_eq!(
        error,
        PackageError::UnsupportedComponentOverride {
            entity_id: "ball".to_owned(),
            entity_type: id("tiny-motion/body"),
            component_id: id("tiny-motion/mass"),
        }
    );
}

#[test]
fn executable_assembly_plan_requires_registered_factories_by_item_id() {
    let registry = tiny_registry();
    let manifest = load_yaml_str(
        r#"
scenario:
  id: tiny_demo
  package: tiny-motion

packages:
  - id: tiny-motion
    version: 0.1.0

domains:
  - type: tiny-motion/kinematics
    factory: kinematics

reactions:
  - type: tiny-motion/integrate
    factory: integrate

entities:
  - id: body
    type: tiny-motion/body
"#,
    )
    .unwrap();

    let factories = FactoryRegistry::new()
        .with_domain(StubDomainFactory)
        .unwrap()
        .with_entity(StubEntityFactory)
        .unwrap();
    let error = AssemblyPlan::from_manifest_for_execution(&manifest, &registry, &factories)
        .expect_err("missing reaction factory should block executable assembly");

    assert_eq!(
        error,
        PackageError::MissingFactory {
            location: "reactions[0].factory".to_owned(),
            item_id: id("tiny-motion/integrate"),
            expected_kind: "reaction",
        }
    );

    let factories = factories.with_reaction(StubReactionFactory).unwrap();
    let plan = AssemblyPlan::from_manifest_for_execution(&manifest, &registry, &factories)
        .expect("registered factories should satisfy executable assembly constraints");

    assert_eq!(
        plan.factory_bindings(),
        &[
            AssemblyFactoryBinding {
                location: "domains[0].factory".to_owned(),
                item_id: id("tiny-motion/kinematics"),
                kind: AssemblyFactoryKind::Domain,
            },
            AssemblyFactoryBinding {
                location: "entities[0].type".to_owned(),
                item_id: id("tiny-motion/body"),
                kind: AssemblyFactoryKind::Entity,
            },
            AssemblyFactoryBinding {
                location: "reactions[0].factory".to_owned(),
                item_id: id("tiny-motion/integrate"),
                kind: AssemblyFactoryKind::Reaction,
            },
        ]
    );
}
