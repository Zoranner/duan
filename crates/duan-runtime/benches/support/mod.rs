use duan::{ComponentBundle, Entity, EntityContext, World};

#[derive(Clone)]
pub struct BenchIntent(pub f64);
duan::intent!(BenchIntent);

#[derive(Clone)]
pub struct BenchPos(pub f64);
duan::reality!(BenchPos);

#[derive(Clone)]
pub struct BenchVel(pub f64);
duan::reality!(BenchVel);

pub struct BenchEntity;

impl Entity for BenchEntity {
    fn bundle() -> impl ComponentBundle + Send + 'static {
        let intent = BenchIntent(0.0);
        let pos = BenchPos(0.0);
        let vel = BenchVel(1.0);

        let _ = intent.0 + pos.0 + vel.0;

        (intent, pos, vel)
    }
}

pub struct DirtyIntentEntity;

impl Entity for DirtyIntentEntity {
    fn tick(ctx: &mut EntityContext) {
        let next = ctx
            .get::<BenchIntent>()
            .map(|intent| intent.0 + 1.0)
            .unwrap_or(1.0);
        ctx.set(BenchIntent(next));
    }

    fn bundle() -> impl ComponentBundle + Send + 'static {
        let intent = BenchIntent(0.0);
        let pos = BenchPos(0.0);
        let vel = BenchVel(1.0);

        let _ = intent.0 + pos.0 + vel.0;

        (intent, pos, vel)
    }
}

pub struct LifecycleChurnEntity;

impl Entity for LifecycleChurnEntity {
    fn tick(ctx: &mut EntityContext) {
        ctx.spawn::<LifecycleChurnEntity>();
        ctx.destroy(ctx.id());
    }

    fn bundle() -> impl ComponentBundle + Send + 'static {
        let intent = BenchIntent(0.0);
        let pos = BenchPos(0.0);
        let vel = BenchVel(1.0);

        let _ = intent.0 + pos.0 + vel.0;

        (intent, pos, vel)
    }
}

pub fn populate(world: &mut World, count: usize) {
    for _ in 0..count {
        world.spawn::<BenchEntity>();
    }
}

pub fn populate_dirty_intent(world: &mut World, count: usize) {
    for _ in 0..count {
        world.spawn::<DirtyIntentEntity>();
    }
}

pub fn populate_lifecycle_churn(world: &mut World, count: usize) {
    for _ in 0..count {
        world.spawn::<LifecycleChurnEntity>();
    }
}
