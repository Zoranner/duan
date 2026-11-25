//! Scenario execution library.

mod error;

pub use error::{ExecError, ExecResult};

use crate::packages::{
    AssemblyPlan, DomainFactory, EntityFactory, FactoryRegistry, ItemId, PackageError,
    ReactionFactory, Registry,
};
use crate::runtime::WorldBuilder;
use crate::scenario::{Manifest, RunOptions};

#[derive(Clone, Debug)]
pub struct Executor {
    pub registry: Registry,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ExecutionReport {
    pub scenario_id: String,
    /// Number of assembly-plan steps; this is not the simulation step count.
    pub planned_steps: usize,
    pub executed_steps: u64,
    pub simulated_time: f64,
    pub entities_planned: usize,
    pub status: ExecutionStatus,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExecutionStatus {
    PlannedOnly,
    Executed,
}

impl Executor {
    pub fn new(registry: Registry) -> Self {
        Self { registry }
    }

    pub fn plan(&self, manifest: &Manifest) -> ExecResult<AssemblyPlan> {
        Ok(AssemblyPlan::from_manifest(manifest, &self.registry)?)
    }

    pub fn plan_for_execution(
        &self,
        manifest: &Manifest,
        factories: &FactoryRegistry,
    ) -> ExecResult<AssemblyPlan> {
        Ok(AssemblyPlan::from_manifest_for_execution(
            manifest,
            &self.registry,
            factories,
        )?)
    }

    pub fn preflight(&self, manifest: &Manifest) -> ExecResult<ExecutionReport> {
        let plan = self.plan(manifest)?;
        let executed_steps = executed_steps(manifest.run.as_ref());

        Ok(ExecutionReport {
            scenario_id: manifest.scenario.id.clone(),
            planned_steps: plan.steps().len(),
            executed_steps,
            simulated_time: simulated_time(manifest.run.as_ref(), executed_steps),
            entities_planned: manifest.entities.len(),
            status: ExecutionStatus::PlannedOnly,
        })
    }

    pub fn execute(
        &self,
        manifest: &Manifest,
        factories: &FactoryRegistry,
    ) -> ExecResult<ExecutionReport> {
        let plan = self.plan_for_execution(manifest, factories)?;
        execute_plan(manifest, factories, plan)
    }
}

pub fn preflight_scenario(scenario: &Manifest, registry: Registry) -> ExecResult<ExecutionReport> {
    Executor::new(registry).preflight(scenario)
}

pub fn execute_scenario(
    scenario: &Manifest,
    registry: Registry,
    factories: &FactoryRegistry,
) -> ExecResult<ExecutionReport> {
    Executor::new(registry).execute(scenario, factories)
}

fn execute_plan(
    manifest: &Manifest,
    factories: &FactoryRegistry,
    plan: AssemblyPlan,
) -> ExecResult<ExecutionReport> {
    let mut builder = WorldBuilder::new();

    for (index, domain) in manifest.domains.iter().enumerate() {
        let factory_id = crate::packages::ItemId::factory_or_type_id(
            domain.factory.as_deref(),
            &domain.type_id,
        )?;
        let factory =
            required_domain_factory(factories, &factory_id, format!("domains[{index}].factory"))?;
        builder = factory.install(builder, &domain.options)?;
    }

    for (index, reaction) in manifest.reactions.iter().enumerate() {
        let factory_id = crate::packages::ItemId::factory_or_type_id(
            reaction.factory.as_deref(),
            &reaction.type_id,
        )?;
        let factory = required_reaction_factory(
            factories,
            &factory_id,
            format!("reactions[{index}].factory"),
        )?;
        builder = factory.install(builder, &reaction.options)?;
    }

    let mut world = builder.try_build()?;

    for (index, entity) in manifest.entities.iter().enumerate() {
        let factory_id = crate::packages::ItemId::new(entity.type_id.clone())?;
        let factory =
            required_entity_factory(factories, &factory_id, format!("entities[{index}].type"))?;
        factory.spawn(&mut world, &entity.components)?;
    }

    let executed_steps = executed_steps(manifest.run.as_ref());
    let delta_time = delta_time(manifest.run.as_ref());
    for _ in 0..executed_steps {
        world.step(delta_time);
    }

    Ok(ExecutionReport {
        scenario_id: manifest.scenario.id.clone(),
        planned_steps: plan.steps().len(),
        executed_steps,
        simulated_time: world.time(),
        entities_planned: manifest.entities.len(),
        status: ExecutionStatus::Executed,
    })
}

fn executed_steps(run: Option<&RunOptions>) -> u64 {
    let Some(run) = run else {
        return 0;
    };
    if let Some(steps) = run.steps {
        return steps;
    }

    match (run.max_time, run.delta_time) {
        (Some(max_time), Some(delta_time)) if delta_time > 0.0 => {
            (max_time / delta_time).ceil().max(0.0) as u64
        }
        _ => 0,
    }
}

fn simulated_time(run: Option<&RunOptions>, executed_steps: u64) -> f64 {
    let Some(run) = run else {
        return 0.0;
    };

    if let Some(delta_time) = run.delta_time {
        executed_steps as f64 * delta_time
    } else {
        run.max_time.unwrap_or(0.0)
    }
}

fn delta_time(run: Option<&RunOptions>) -> f64 {
    run.and_then(|run| run.delta_time).unwrap_or(0.0)
}

fn required_domain_factory<'a>(
    factories: &'a FactoryRegistry,
    item_id: &ItemId,
    location: impl Into<String>,
) -> ExecResult<&'a dyn DomainFactory> {
    factories
        .domain(item_id)
        .ok_or_else(|| missing_factory(location, item_id, "domain").into())
}

fn required_entity_factory<'a>(
    factories: &'a FactoryRegistry,
    item_id: &ItemId,
    location: impl Into<String>,
) -> ExecResult<&'a dyn EntityFactory> {
    factories
        .entity(item_id)
        .ok_or_else(|| missing_factory(location, item_id, "entity").into())
}

fn required_reaction_factory<'a>(
    factories: &'a FactoryRegistry,
    item_id: &ItemId,
    location: impl Into<String>,
) -> ExecResult<&'a dyn ReactionFactory> {
    factories
        .reaction(item_id)
        .ok_or_else(|| missing_factory(location, item_id, "reaction").into())
}

fn missing_factory(
    location: impl Into<String>,
    item_id: &ItemId,
    expected_kind: &'static str,
) -> PackageError {
    PackageError::MissingFactory {
        location: location.into(),
        item_id: item_id.clone(),
        expected_kind,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packages::{
        DomainFactory, EntityDescriptor, EntityFactory, FactoryRegistry, ItemId, Package,
        PackageError, PackageId, Registry,
    };
    use crate::runtime::{Entity, World, WorldBuilder};
    use crate::scenario::load_yaml_str;
    use std::collections::BTreeMap;

    #[derive(Debug)]
    struct TestDomainFactory;

    impl DomainFactory for TestDomainFactory {
        fn item_id(&self) -> &'static str {
            "tiny-motion/kinematics"
        }

        fn describe(&self) -> String {
            "test domain".to_owned()
        }

        fn install(
            &self,
            builder: WorldBuilder,
            _options: &BTreeMap<String, crate::scenario::Value>,
        ) -> crate::packages::PackageResult<WorldBuilder> {
            Ok(builder)
        }
    }

    #[derive(Debug)]
    struct TestEntityFactory;

    impl EntityFactory for TestEntityFactory {
        fn item_id(&self) -> &'static str {
            "tiny-motion/body"
        }

        fn describe(&self) -> String {
            "test entity".to_owned()
        }

        fn spawn(
            &self,
            world: &mut World,
            _components: &BTreeMap<String, crate::scenario::Value>,
        ) -> crate::packages::PackageResult<()> {
            world.spawn::<TestBody>();
            Ok(())
        }
    }

    struct TestBody;

    impl Entity for TestBody {
        fn bundle() -> impl crate::runtime::ComponentBundle + Send + 'static {}
    }

    #[test]
    fn execution_reports_missing_factory_when_registry_changes_after_preflight() {
        let registry = Registry::new()
            .install(
                Package::builder(PackageId::new("tiny-motion").unwrap())
                    .domain(id("tiny-motion/kinematics"))
                    .entity(EntityDescriptor::new(id("tiny-motion/body")))
                    .build(),
            )
            .unwrap();
        let manifest = load_yaml_str(
            r#"
scenario:
  id: stale_factory_demo
  package: tiny-motion

packages:
  - id: tiny-motion
    version: 0.1.0

domains:
  - type: tiny-motion/kinematics

entities:
  - id: body
    type: tiny-motion/body
"#,
        )
        .unwrap();
        let runner = Executor::new(registry);
        let factories = FactoryRegistry::new()
            .with_domain(TestDomainFactory)
            .unwrap()
            .with_entity(TestEntityFactory)
            .unwrap();
        let plan = runner
            .plan_for_execution(&manifest, &factories)
            .expect("preflight sees all factories");
        let factories_after_preflight = FactoryRegistry::new()
            .with_entity(TestEntityFactory)
            .unwrap();
        let item_id = ItemId::new("tiny-motion/kinematics".to_owned()).unwrap();

        let Err(ExecError::Package(error)) =
            execute_plan(&manifest, &factories_after_preflight, plan)
        else {
            panic!("expected package error");
        };

        let PackageError::MissingFactory {
            location,
            item_id: actual_item_id,
            expected_kind,
        } = error
        else {
            panic!("expected missing factory error");
        };
        assert_eq!(location, "domains[0].factory");
        assert_eq!(actual_item_id, item_id);
        assert_eq!(expected_kind, "domain");
    }

    fn id(value: &str) -> ItemId {
        ItemId::new(value.to_owned()).unwrap()
    }
}
