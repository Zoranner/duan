use duan::execution::{preflight_scenario, ExecError, ExecutionStatus, Executor};
use duan::packages::{
    ComponentDescriptor, DomainFactory, EntityDescriptor, EntityFactory, FactoryRegistry, ItemId,
    Package, PackageError, PackageId, ReactionFactory, Registry, Schema,
};
use duan::runtime::{
    component_set, domain_set, reality, Domain, DomainContext, Entity, World, WorldBuilder,
};
use duan::scenario::load_yaml_str;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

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
        Ok(builder.domain(CountingDomain {}))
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
        world: &mut World,
        _components: &BTreeMap<String, duan::scenario::Value>,
    ) -> duan::packages::PackageResult<()> {
        world.spawn::<Body>();
        Ok(())
    }
}

#[derive(Clone)]
struct Position;
reality!(Position);

struct Body;

impl Entity for Body {
    fn bundle() -> impl duan::runtime::ComponentBundle + Send + 'static {
        (Position,)
    }
}

struct CountingDomain {}

static COUNTING_DOMAIN_STEPS: AtomicU64 = AtomicU64::new(0);

impl Domain for CountingDomain {
    type Writes = component_set!(Position);
    type Reads = component_set!();
    type After = domain_set!();

    fn compute(&mut self, _ctx: &mut DomainContext<Self>, _delta_time: f64) {
        COUNTING_DOMAIN_STEPS.fetch_add(1, Ordering::SeqCst);
    }
}

#[test]
fn planned_only_runner_reports_tiny_scenario_audit() {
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

reactions:
  - type: tiny-motion/integrate

entities:
  - id: ball
    type: tiny-motion/body
    components:
      tiny-motion/position: { x: 1.0, y: 2.0 }

run:
  delta_time: 0.25
  max_time: 0.6
"#,
    )
    .unwrap();

    let runner = Executor::new(registry.clone());
    let plan = runner.plan(&manifest).unwrap();
    let report = preflight_scenario(&manifest, registry).unwrap();

    assert_eq!(plan.steps().len(), 5);
    assert_eq!(report.scenario_id, "tiny_demo");
    assert_eq!(report.planned_steps, 5);
    assert_eq!(report.executed_steps, 3);
    assert_eq!(report.simulated_time, 0.75);
    assert_eq!(report.entities_planned, 1);
    assert_eq!(report.status, ExecutionStatus::PlannedOnly);
}

#[test]
fn planned_only_runner_propagates_missing_item_errors() {
    let runner = Executor::new(tiny_registry());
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

    let ExecError::Package(error) = runner.preflight(&manifest).unwrap_err() else {
        panic!("expected package error");
    };

    let PackageError::MissingItem { location, item_id } = error else {
        panic!("expected missing item error");
    };
    assert_eq!(location, "domains[0].type");
    assert_eq!(item_id, id("tiny-motion/missing-domain"));
}

#[test]
fn planned_only_runner_propagates_unsupported_component_override_errors() {
    let runner = Executor::new(tiny_registry());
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

    let ExecError::Package(error) = runner.preflight(&manifest).unwrap_err() else {
        panic!("expected package error");
    };

    let PackageError::UnsupportedComponentOverride {
        entity_id,
        entity_type,
        component_id,
    } = error
    else {
        panic!("expected unsupported component override error");
    };
    assert_eq!(entity_id, "ball");
    assert_eq!(entity_type, id("tiny-motion/body"));
    assert_eq!(component_id, id("tiny-motion/mass"));
}

#[test]
fn runner_exposes_execution_plan_factory_preflight_without_running_runtime() {
    let runner = Executor::new(tiny_registry());
    let manifest = load_yaml_str(
        r#"
scenario:
  id: factory_demo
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

    let report = runner.preflight(&manifest).unwrap();
    assert_eq!(report.status, ExecutionStatus::PlannedOnly);

    let factories = FactoryRegistry::new()
        .with_domain(StubDomainFactory)
        .unwrap()
        .with_entity(StubEntityFactory)
        .unwrap();
    let ExecError::Package(error) = runner
        .plan_for_execution(&manifest, &factories)
        .expect_err("execution preflight should require all declared factories")
    else {
        panic!("expected package error");
    };
    let PackageError::MissingFactory {
        location,
        item_id,
        expected_kind,
    } = error
    else {
        panic!("expected missing factory error");
    };
    assert_eq!(location, "reactions[0].factory");
    assert_eq!(item_id, id("tiny-motion/integrate"));
    assert_eq!(expected_kind, "reaction");

    let factories = factories.with_reaction(StubReactionFactory).unwrap();
    let executable_plan = runner
        .plan_for_execution(&manifest, &factories)
        .expect("all declared factories are registered");
    assert_eq!(executable_plan.factory_bindings().len(), 3);
}

#[test]
fn runner_executes_runtime_steps_with_registered_factories() {
    COUNTING_DOMAIN_STEPS.store(0, Ordering::SeqCst);
    let runner = Executor::new(tiny_registry());
    let manifest = load_yaml_str(
        r#"
scenario:
  id: executable_demo
  package: tiny-motion

packages:
  - id: tiny-motion
    version: 0.1.0

domains:
  - type: tiny-motion/kinematics

entities:
  - id: body
    type: tiny-motion/body

run:
  delta_time: 0.25
  steps: 4
"#,
    )
    .unwrap();
    let factories = FactoryRegistry::new()
        .with_domain(StubDomainFactory)
        .unwrap()
        .with_entity(StubEntityFactory)
        .unwrap();

    let report = runner
        .execute(&manifest, &factories)
        .expect("registered factories should execute runtime world");

    assert_eq!(report.status, ExecutionStatus::Executed);
    assert_eq!(report.executed_steps, 4);
    assert_eq!(report.simulated_time, 1.0);
    assert_eq!(COUNTING_DOMAIN_STEPS.load(Ordering::SeqCst), 4);
}
