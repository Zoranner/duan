use duan::packages::{ProjectionRegistry, Value};
use duan::{ComponentBundle, Entity, World};
use example_naval_motion::Position2;

struct Probe;

impl Entity for Probe {
    fn bundle() -> impl ComponentBundle + Send + 'static {
        (Position2::new(12.0, 34.0),)
    }
}

#[test]
fn projects_example_naval_position_component() {
    let mut world = World::new();
    let id = world.spawn::<Probe>();

    let projected = ProjectionRegistry::from_inventory().project_entity(&world, id);
    let fields = projected["example-naval-motion/position-2"]
        .as_mapping()
        .expect("position fields");

    assert_eq!(fields.get(Value::from("x")), Some(&Value::from(12.0)));
    assert_eq!(fields.get(Value::from("y")), Some(&Value::from(34.0)));
}
