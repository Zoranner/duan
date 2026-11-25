use duan_runtime::prelude::*;
use duan_runtime::Timer;
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Clone, Debug, PartialEq)]
struct IntentValue(pub u32);
duan_runtime::intent!(IntentValue);

#[derive(Clone, Debug, PartialEq)]
struct RealityValue(pub u32);
duan_runtime::reality!(RealityValue);

struct IntentEntity;

impl Entity for IntentEntity {
    fn bundle() -> impl ComponentBundle + Send + 'static {
        (IntentValue(0),)
    }

    fn tick(ctx: &mut EntityContext) {
        ctx.set(IntentValue(1));
    }
}

struct RealityEntity;

impl Entity for RealityEntity {
    fn bundle() -> impl ComponentBundle + Send + 'static {
        (RealityValue(7),)
    }
}

static TICK_ORDER: OnceLock<Mutex<Vec<u32>>> = OnceLock::new();

fn tick_order() -> &'static Mutex<Vec<u32>> {
    TICK_ORDER.get_or_init(|| Mutex::new(Vec::new()))
}

struct OrderedEntity;

impl Entity for OrderedEntity {
    fn tick(ctx: &mut EntityContext) {
        tick_order().lock().unwrap().push(ctx.id().local_index());
    }
}

struct ReadIntentDomain {
    seen: Arc<Mutex<Vec<u32>>>,
}

impl Domain for ReadIntentDomain {
    type Writes = duan_runtime::component_set!();
    type Reads = duan_runtime::component_set!(IntentValue);
    type After = duan_runtime::domain_set!();

    fn compute(&mut self, ctx: &mut DomainContext<Self>, _delta_time: f64) {
        let seen: Vec<u32> = ctx
            .each::<IntentValue>()
            .map(|(_, value)| value.0)
            .collect();
        self.seen.lock().unwrap().extend(seen);
    }
}

struct DestroyEvent {
    id: EntityId,
}

impl Event for DestroyEvent {
    fn event_name(&self) -> &'static str {
        "destroy-event"
    }
}

struct TimerProbeEvent {
    id: EntityId,
}

impl Event for TimerProbeEvent {
    fn event_name(&self) -> &'static str {
        "timer-probe-event"
    }
}

struct SpawnEvent;

impl Event for SpawnEvent {
    fn event_name(&self) -> &'static str {
        "spawn-event"
    }
}

struct EmitDestroyEvent;

impl Domain for EmitDestroyEvent {
    type Writes = duan_runtime::component_set!();
    type Reads = duan_runtime::component_set!(RealityValue);
    type After = duan_runtime::domain_set!();

    fn compute(&mut self, ctx: &mut DomainContext<Self>, _delta_time: f64) {
        let ids: Vec<_> = ctx.entities::<RealityValue>().collect();
        for id in ids {
            ctx.emit(DestroyEvent { id });
        }
    }
}

struct EmitTimerProbeEvent;

impl Domain for EmitTimerProbeEvent {
    type Writes = duan_runtime::component_set!();
    type Reads = duan_runtime::component_set!(RealityValue);
    type After = duan_runtime::domain_set!();

    fn compute(&mut self, ctx: &mut DomainContext<Self>, _delta_time: f64) {
        let ids: Vec<_> = ctx.entities::<RealityValue>().collect();
        for id in ids {
            ctx.emit(TimerProbeEvent { id });
        }
    }
}

struct EmitSpawnEvent;

impl Domain for EmitSpawnEvent {
    type Writes = duan_runtime::component_set!();
    type Reads = duan_runtime::component_set!();
    type After = duan_runtime::domain_set!();

    fn compute(&mut self, ctx: &mut DomainContext<Self>, _delta_time: f64) {
        ctx.emit(SpawnEvent);
    }
}

struct DestroyInReaction;

impl Reaction<DestroyEvent> for DestroyInReaction {
    fn react(&mut self, event: &DestroyEvent, world: &mut World) {
        world.destroy(event.id);
    }
}

struct ObserveDestroyVisibility {
    states: Arc<Mutex<Vec<bool>>>,
}

impl Observer<DestroyEvent> for ObserveDestroyVisibility {
    fn observe(&mut self, event: &DestroyEvent, world: &World) {
        self.states.lock().unwrap().push(world.is_alive(event.id));
    }
}

struct ObserveTimerVisibility {
    states: Arc<Mutex<Vec<bool>>>,
}

impl Observer<TimerProbeEvent> for ObserveTimerVisibility {
    fn observe(&mut self, event: &TimerProbeEvent, world: &World) {
        self.states.lock().unwrap().push(world.is_alive(event.id));
    }
}

struct SpawnInReaction {
    spawned_id: Arc<Mutex<Option<EntityId>>>,
}

impl Reaction<SpawnEvent> for SpawnInReaction {
    fn react(&mut self, _event: &SpawnEvent, world: &mut World) {
        let id = world.spawn::<RealityEntity>();
        *self.spawned_id.lock().unwrap() = Some(id);
    }
}

struct ObserveSpawnVisibility {
    spawned_id: Arc<Mutex<Option<EntityId>>>,
    states: Arc<Mutex<Vec<bool>>>,
}

impl Observer<SpawnEvent> for ObserveSpawnVisibility {
    fn observe(&mut self, _event: &SpawnEvent, world: &World) {
        let state = self
            .spawned_id
            .lock()
            .unwrap()
            .map(|id| world.is_alive(id))
            .unwrap_or(false);
        self.states.lock().unwrap().push(state);
    }
}

#[test]
fn entity_phase_intent_is_visible_to_domain_in_same_step() {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let mut world = World::builder()
        .domain(ReadIntentDomain {
            seen: Arc::clone(&seen),
        })
        .build();

    world.spawn::<IntentEntity>();
    world.step(0.1);

    assert_eq!(*seen.lock().unwrap(), vec![1]);
}

#[test]
fn reaction_destroy_is_not_visible_inside_the_same_event_dispatch() {
    let states = Arc::new(Mutex::new(Vec::new()));
    let mut world = World::builder()
        .domain(EmitDestroyEvent)
        .on::<DestroyEvent>(DestroyInReaction)
        .observe::<DestroyEvent>(ObserveDestroyVisibility {
            states: Arc::clone(&states),
        })
        .build();

    let id = world.spawn::<RealityEntity>();
    world.step(0.1);

    assert_eq!(*states.lock().unwrap(), vec![true]);
    assert!(!world.is_alive(id));
}

#[test]
fn timer_self_destruct_is_not_visible_inside_the_same_event_dispatch() {
    let states = Arc::new(Mutex::new(Vec::new()));
    let mut world = World::builder()
        .domain(EmitTimerProbeEvent)
        .observe::<TimerProbeEvent>(ObserveTimerVisibility {
            states: Arc::clone(&states),
        })
        .build();

    let id = world.spawn::<RealityEntity>();
    world.schedule_timer(id, Timer::self_destruct(world.time() + 0.1));
    world.step(0.1);

    assert_eq!(*states.lock().unwrap(), vec![true]);
    assert!(!world.is_alive(id));
}

#[test]
fn reaction_spawn_is_not_visible_inside_the_same_event_dispatch() {
    let spawned_id = Arc::new(Mutex::new(None));
    let states = Arc::new(Mutex::new(Vec::new()));
    let mut world = World::builder()
        .domain(EmitSpawnEvent)
        .on::<SpawnEvent>(SpawnInReaction {
            spawned_id: Arc::clone(&spawned_id),
        })
        .observe::<SpawnEvent>(ObserveSpawnVisibility {
            spawned_id: Arc::clone(&spawned_id),
            states: Arc::clone(&states),
        })
        .build();

    world.step(0.1);

    let id = spawned_id
        .lock()
        .unwrap()
        .expect("reaction should reserve an id");
    assert_eq!(*states.lock().unwrap(), vec![false]);
    assert!(world.is_alive(id));
}

#[test]
fn destroyed_entity_slots_are_reused_after_cleanup() {
    let mut world = World::new();
    let first = world.spawn::<RealityEntity>();

    world.destroy(first);
    world.step(0.1);

    let second = world.spawn::<RealityEntity>();

    assert_eq!(first.local_index(), second.local_index());
    assert_ne!(first.generation(), second.generation());
}

#[test]
fn entity_ticks_follow_entity_id_order() {
    tick_order().lock().unwrap().clear();

    let mut world = World::new();
    let first = world.spawn::<OrderedEntity>();
    let second = world.spawn::<OrderedEntity>();
    let third = world.spawn::<OrderedEntity>();

    world.step(0.1);

    assert_eq!(
        *tick_order().lock().unwrap(),
        vec![
            first.local_index(),
            second.local_index(),
            third.local_index(),
        ]
    );
}
