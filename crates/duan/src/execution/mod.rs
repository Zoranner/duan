//! Scenario execution library.

mod error;
mod observer;
mod output;

pub use error::{ExecError, ExecResult};
pub use observer::{
    EntityFrame, EventRecord, FrameRecord, RunMetrics, RunObserver, FORMAT_VERSION,
};
pub use output::{resolve_output_path, OutputSession};

use crate::packages::{
    AssemblyPlan, DomainFactory, EntityFactory, EventSink, FactoryRegistry, ItemId, PackageError,
    ProjectionRegistry, ReactionFactory, Registry,
};
use crate::runtime::{World, WorldBuilder};
use crate::scenario::{Manifest, RunOptions, Value};

use std::path::Path;
use std::sync::{Arc, Mutex};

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
    pub entities_alive: usize,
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
            entities_alive: manifest.entities.len(),
            status: ExecutionStatus::PlannedOnly,
        })
    }

    pub fn execute(
        &self,
        manifest: &Manifest,
        factories: &FactoryRegistry,
    ) -> ExecResult<ExecutionReport> {
        self.execute_with_observer(manifest, factories, &ProjectionRegistry::new(), None)
    }

    /// 带投影和观察者的执行入口
    pub fn execute_with_observer(
        &self,
        manifest: &Manifest,
        factories: &FactoryRegistry,
        projections: &ProjectionRegistry,
        observer: Option<&mut dyn RunObserver>,
    ) -> ExecResult<ExecutionReport> {
        let plan = self.plan_for_execution(manifest, factories)?;
        execute_plan(manifest, factories, plan, projections, observer)
    }

    /// 按场景声明的 `outputs` 写出帧、事件和指标
    pub fn execute_recorded(
        &self,
        manifest: &Manifest,
        scenario_path: &Path,
        factories: &FactoryRegistry,
        projections: &ProjectionRegistry,
    ) -> ExecResult<ExecutionReport> {
        let mut session = OutputSession::from_manifest(manifest, scenario_path)?;
        let observer = session
            .as_mut()
            .map(|session| session as &mut dyn RunObserver);
        self.execute_with_observer(manifest, factories, projections, observer)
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
    projections: &ProjectionRegistry,
    mut observer: Option<&mut dyn RunObserver>,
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

    let captured_events = Arc::new(CapturingSink::default());
    for projector in projections.events() {
        builder = projector.install(builder, captured_events.clone());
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

    if let Some(observer) = observer.as_mut() {
        observer.on_start(manifest)?;
    }
    emit_frame(&world, projections, 0, &mut observer)?;

    for step in 1..=executed_steps {
        world.step(delta_time);
        for (event_id, payload) in captured_events.take() {
            if let Some(observer) = observer.as_mut() {
                observer.on_event(&EventRecord {
                    format_version: FORMAT_VERSION,
                    time: world.time(),
                    step,
                    event_id,
                    payload,
                })?;
            }
        }
        emit_frame(&world, projections, step, &mut observer)?;
    }

    let report = ExecutionReport {
        scenario_id: manifest.scenario.id.clone(),
        planned_steps: plan.steps().len(),
        executed_steps,
        simulated_time: world.time(),
        entities_planned: manifest.entities.len(),
        entities_alive: world.entity_count(),
        status: ExecutionStatus::Executed,
    };
    if let Some(observer) = observer.as_mut() {
        observer.on_finish(&report)?;
    }
    Ok(report)
}

fn emit_frame(
    world: &World,
    projections: &ProjectionRegistry,
    step: u64,
    observer: &mut Option<&mut dyn RunObserver>,
) -> ExecResult<()> {
    let Some(observer) = observer.as_mut() else {
        return Ok(());
    };
    let entities = world
        .entity_ids()
        .map(|id| EntityFrame {
            id: id.to_string(),
            type_id: world.entity_type(id).map(str::to_owned),
            components: projections.project_entity(world, id),
        })
        .collect();
    observer.on_frame(&FrameRecord {
        format_version: FORMAT_VERSION,
        time: world.time(),
        step,
        entities,
    })
}

#[derive(Default)]
struct CapturingSink {
    events: Mutex<Vec<(String, Value)>>,
}

impl CapturingSink {
    fn take(&self) -> Vec<(String, Value)> {
        std::mem::take(&mut *self.events.lock().expect("event capture lock"))
    }
}

impl EventSink for CapturingSink {
    fn record(&self, event_id: &'static str, value: Value) {
        self.events
            .lock()
            .expect("event capture lock")
            .push((event_id.to_owned(), value));
    }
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

        let Err(ExecError::Package(error)) = execute_plan(
            &manifest,
            &factories_after_preflight,
            plan,
            &ProjectionRegistry::new(),
            None,
        ) else {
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
