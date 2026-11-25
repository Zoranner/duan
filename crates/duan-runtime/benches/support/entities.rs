use super::components::{
    BenchCombatScore, BenchDetection, BenchHealth, BenchIntent, BenchLifecycleScore, BenchMetricA,
    BenchMetricB, BenchMetricC, BenchMetricD, BenchPos, BenchVel,
};
use duan_runtime::{ComponentBundle, Entity, EntityContext, World};

pub struct BenchEntity;

impl Entity for BenchEntity {
    fn bundle() -> impl ComponentBundle + Send + 'static {
        (
            BenchIntent(0.0),
            BenchPos(0.0),
            BenchVel(1.0),
            BenchHealth(100.0),
            BenchDetection(0.0),
            BenchCombatScore(0.0),
            BenchLifecycleScore(0.0),
            BenchMetricA(0.0),
            BenchMetricB(0.0),
            BenchMetricC(0.0),
            BenchMetricD(0.0),
        )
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
        BenchEntity::bundle()
    }
}

pub struct LifecycleChurnEntity;

impl Entity for LifecycleChurnEntity {
    fn tick(ctx: &mut EntityContext) {
        ctx.spawn::<LifecycleChurnEntity>();
        ctx.destroy(ctx.id());
    }

    fn bundle() -> impl ComponentBundle + Send + 'static {
        BenchEntity::bundle()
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
