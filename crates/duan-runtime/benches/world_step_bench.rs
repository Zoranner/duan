use criterion::{criterion_group, criterion_main, Criterion};

mod support;

fn bench_empty_step(c: &mut Criterion) {
    c.bench_function("world_step_empty", |b| {
        b.iter(|| {
            let mut world = duan_runtime::World::new();
            world.step(0.016);
        });
    });
}

fn bench_entity_heavy_step(c: &mut Criterion) {
    c.bench_function("world_step_10k_entities", |b| {
        let mut world = duan_runtime::World::new();
        support::entities::populate(&mut world, 10_000);
        b.iter(|| {
            world.step(0.016);
        });
    });
}

fn bench_entity_dirty_intent_step(c: &mut Criterion) {
    c.bench_function("world_step_10k_entities_dirty_intent", |b| {
        let mut world = duan_runtime::World::new();
        support::entities::populate_dirty_intent(&mut world, 10_000);
        b.iter(|| {
            world.step(0.016);
        });
    });
}

fn bench_entity_lifecycle_churn_step(c: &mut Criterion) {
    c.bench_function("world_step_10k_entities_lifecycle_churn", |b| {
        let mut world = duan_runtime::World::new();
        support::entities::populate_lifecycle_churn(&mut world, 10_000);
        b.iter(|| {
            world.step(0.016);
        });
    });
}

criterion_group!(
    world_step,
    bench_empty_step,
    bench_entity_heavy_step,
    bench_entity_dirty_intent_step,
    bench_entity_lifecycle_churn_step
);
criterion_main!(world_step);
