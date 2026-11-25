use std::sync::Arc;

use duan::packages::{ComponentProjector, EventProjector, EventSink, ProjectionRegistry, Value};
use duan::{Entity, EntityId, World, WorldBuilder};

#[derive(Clone, Default)]
struct Health {
    current: f64,
}

duan::reality!(Health);

#[derive(Clone, Default)]
struct Intent;

duan::belief!(Intent);

struct Trooper;

impl Entity for Trooper {
    fn bundle() -> impl duan::ComponentBundle + Send + 'static {
        (Health { current: 42.0 }, Intent)
    }
}

struct HealthProjector;

impl ComponentProjector for HealthProjector {
    fn item_id(&self) -> &'static str {
        "duan/health"
    }

    fn project(&self, world: &World, entity: EntityId) -> Option<Value> {
        let health = world.get::<Health>(entity)?;
        let mut fields = Value::Mapping(Default::default());
        fields
            .as_mapping_mut()?
            .insert(Value::from("current"), Value::from(health.current));
        Some(fields)
    }
}

struct StubEventProjector(&'static str);

impl EventProjector for StubEventProjector {
    fn item_id(&self) -> &'static str {
        self.0
    }

    fn install(&self, builder: WorldBuilder, _sink: Arc<dyn EventSink>) -> WorldBuilder {
        builder
    }
}

#[test]
fn projects_registered_components() {
    let mut world = World::new();
    let id = world.spawn::<Trooper>();
    let mut registry = ProjectionRegistry::new();
    registry.register_component(Box::new(HealthProjector));

    let projected = registry.project_entity(&world, id);

    assert_eq!(projected.len(), 1);
    let fields = projected["duan/health"]
        .as_mapping()
        .expect("projected map");
    assert_eq!(fields.get(Value::from("current")), Some(&Value::from(42.0)));
}

#[test]
fn belief_components_stay_out_of_projection() {
    let mut world = World::new();
    let id = world.spawn::<Trooper>();
    let registry = ProjectionRegistry::new();

    let projected = registry.project_entity(&world, id);

    assert!(projected.is_empty());
}

#[test]
fn event_projectors_iterate_in_item_id_order() {
    let mut registry = ProjectionRegistry::new();
    registry.register_event(Box::new(StubEventProjector("duan/zeta")));
    registry.register_event(Box::new(StubEventProjector("duan/alpha")));

    let ids: Vec<_> = registry
        .events()
        .map(|projector| projector.item_id())
        .collect();

    assert_eq!(ids, vec!["duan/alpha", "duan/zeta"]);
}
