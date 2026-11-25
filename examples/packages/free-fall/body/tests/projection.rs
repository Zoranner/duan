use duan::packages::{ProjectionRegistry, Value};
use duan::{ComponentBundle, Entity, World};
use example_freefall_physics::Position2;

struct Probe;

impl Entity for Probe {
    fn bundle() -> impl ComponentBundle + Send + 'static {
        (Position2::new(1.5, 2.5),)
    }
}

#[test]
fn projects_example_position_component() {
    let mut world = World::new();
    let id = world.spawn::<Probe>();

    let projected = ProjectionRegistry::from_inventory().project_entity(&world, id);
    let fields = projected["example-freefall-physics/position-2"]
        .as_mapping()
        .expect("position fields");

    assert_eq!(fields.get(Value::from("x")), Some(&Value::from(1.5)));
    assert_eq!(fields.get(Value::from("y")), Some(&Value::from(2.5)));
}
