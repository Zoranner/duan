use std::sync::{Arc, Mutex};

use duan::packages::{EventSink, ProjectionRegistry, Value};
use duan::{ComponentBundle, Domain, DomainContext, Entity, World};

#[duan::component(id = "health", kind = "reality")]
#[derive(Clone, Default)]
struct Health {
    current: f64,
    alive: bool,
}

#[duan::component(id = "plan", kind = "belief")]
#[derive(Clone, Default)]
struct Plan {
    target: f64,
}

#[duan::event(id = "hit")]
#[derive(Debug)]
struct Hit {
    damage: f64,
}

struct Trooper;

impl Entity for Trooper {
    fn bundle() -> impl ComponentBundle + Send + 'static {
        (
            Health {
                current: 42.0,
                alive: true,
            },
            Plan { target: 7.0 },
        )
    }
}

struct Emitter;

impl Domain for Emitter {
    type Writes = duan::component_set!();
    type Reads = duan::component_set!();
    type After = duan::domain_set!();

    fn compute(&mut self, ctx: &mut DomainContext<Self>, _delta_time: f64) {
        ctx.emit(Hit { damage: 3.0 });
    }
}

#[derive(Default)]
struct RecordingSink {
    records: Mutex<Vec<(&'static str, Value)>>,
}

impl EventSink for RecordingSink {
    fn record(&self, event_id: &'static str, value: Value) {
        self.records
            .lock()
            .expect("recording sink lock")
            .push((event_id, value));
    }
}

#[test]
fn inventory_registers_generated_projectors() {
    let registry = ProjectionRegistry::from_inventory();

    assert!(registry.component("duan/health").is_some());
    assert!(registry.component("duan/plan").is_none());
    assert!(registry.event("duan/hit").is_some());
}

#[test]
fn generated_component_projector_reads_world_state() {
    let mut world = World::new();
    let id = world.spawn::<Trooper>();
    let registry = ProjectionRegistry::from_inventory();

    let projected = registry.project_entity(&world, id);
    let fields = projected["duan/health"]
        .as_mapping()
        .expect("projected health fields");

    assert_eq!(world.get::<Plan>(id).expect("plan component").target, 7.0);
    assert_eq!(fields.get(Value::from("current")), Some(&Value::from(42.0)));
    assert_eq!(fields.get(Value::from("alive")), Some(&Value::from(true)));
    assert!(!projected.contains_key("duan/plan"));
}

#[test]
fn generated_event_projector_records_runtime_events() {
    let registry = ProjectionRegistry::from_inventory();
    let sink = Arc::new(RecordingSink::default());
    let builder = World::builder().domain(Emitter);
    let mut world = registry
        .event("duan/hit")
        .expect("generated hit projector")
        .install(builder, sink.clone())
        .build();

    world.step(0.01);

    let records = sink.records.lock().expect("recording sink lock");
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].0, "duan/hit");
    let fields = records[0].1.as_mapping().expect("projected event fields");
    assert_eq!(fields.get(Value::from("damage")), Some(&Value::from(3.0)));
}
