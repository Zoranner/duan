use duan::{ComponentBundle, Entity, World};

#[derive(Clone, Default)]
struct Tick;

duan::reality!(Tick);

struct Plain;

#[duan::entity(id = "named")]
impl Entity for Plain {
    fn bundle() -> impl ComponentBundle + Send + 'static {
        (Tick,)
    }
}

#[test]
fn entity_ids_are_sorted_and_stable() {
    let mut world = World::new();
    let first = world.spawn::<Plain>();
    let second = world.spawn::<Plain>();

    let ids: Vec<_> = world.entity_ids().collect();

    assert_eq!(ids, vec![first.min(second), first.max(second)]);
}

#[test]
fn entity_type_prefers_the_declared_item_id() {
    let mut world = World::new();
    let id = world.spawn::<Plain>();

    assert_eq!(world.entity_type(id), Some(Plain::ITEM_ID));
    assert_eq!(Plain::ITEM_ID, "duan/named");
}

#[test]
fn destroyed_entities_leave_introspection() {
    let mut world = World::new();
    let id = world.spawn::<Plain>();

    world.destroy(id);

    assert_eq!(world.entity_ids().count(), 0);
    assert_eq!(world.entity_type(id), None);
}

#[test]
fn reaction_spawned_entities_appear_in_introspection() {
    use duan::{Domain, DomainContext, Reaction};

    struct Signal;

    impl duan::Event for Signal {
        fn event_name(&self) -> &'static str {
            "signal"
        }
    }

    struct Spawner;

    impl Reaction<Signal> for Spawner {
        fn react(&mut self, _event: &Signal, world: &mut World) {
            world.spawn::<Plain>();
        }
    }

    struct Emitter;

    impl Domain for Emitter {
        type Writes = duan::component_set!();
        type Reads = duan::component_set!();
        type After = duan::domain_set!();

        fn compute(&mut self, ctx: &mut DomainContext<Self>, _delta_time: f64) {
            ctx.emit(Signal);
        }
    }

    let mut world = World::builder().domain(Emitter).on(Spawner).build();

    world.step(0.01);

    let ids: Vec<_> = world.entity_ids().collect();
    assert_eq!(ids.len(), 1);
    assert_eq!(world.entity_type(ids[0]), Some(Plain::ITEM_ID));
}
