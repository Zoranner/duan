use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

use duan_runtime::{Domain, DomainContext, World, WorldBuilder};

use super::components::{
    BenchCombatScore, BenchDetection, BenchHealth, BenchIntent, BenchLifecycleScore, BenchMetricA,
    BenchMetricB, BenchMetricC, BenchMetricD, BenchPos, BenchVel,
};
use super::entities::{BenchEntity, DirtyIntentEntity, LifecycleChurnEntity};
use super::events::{BenchEvent, CountObserver, CountReaction};
use super::report::BenchObservation;
use super::workloads::{WorkloadKind, WorkloadSpec};

#[derive(Clone, Debug, Default)]
pub struct BenchCounters {
    pub events: u64,
    pub reactions: u64,
    pub observers: u64,
    pub spawns: u64,
    pub destroys: u64,
    pub domain_computes: u64,
    pub reaction_payload_sum: u64,
    pub observer_payload_sum: u64,
}

#[derive(Clone)]
struct CounterHandle {
    inner: Arc<Mutex<BenchCounters>>,
}

impl CounterHandle {
    fn new(inner: Arc<Mutex<BenchCounters>>) -> Self {
        Self { inner }
    }

    fn bump_domain(&self) {
        self.inner.lock().unwrap().domain_computes += 1;
    }

    fn emit_event(&self) -> u64 {
        let mut counters = self.inner.lock().unwrap();
        counters.events += 1;
        counters.events
    }

    fn count_spawn_destroy(&self, count: usize) {
        let mut counters = self.inner.lock().unwrap();
        counters.spawns += count as u64;
        counters.destroys += count as u64;
    }
}

pub fn install_event_handlers(
    builder: WorldBuilder,
    counters: Arc<Mutex<BenchCounters>>,
) -> WorldBuilder {
    builder
        .on::<BenchEvent>(CountReaction {
            counters: Arc::clone(&counters),
        })
        .observe::<BenchEvent>(CountObserver { counters })
}

pub fn build_world_for_spec(spec: &WorkloadSpec) -> (World, Arc<Mutex<BenchCounters>>) {
    match spec.kind {
        WorkloadKind::MotionOnly
        | WorkloadKind::MotionDetection
        | WorkloadKind::MotionDetectionCombat
        | WorkloadKind::CombatLifecycleChurn => build_synthetic_world(spec),
        _ => build_runtime_world(spec),
    }
}

pub fn build_runtime_world(spec: &WorkloadSpec) -> (World, Arc<Mutex<BenchCounters>>) {
    let counters = Arc::new(Mutex::new(BenchCounters::default()));
    let handle = CounterHandle::new(Arc::clone(&counters));
    let mut builder = World::builder();

    if spec.domain_count > 0 {
        builder = builder.domain(RuntimeDomainA {
            counters: handle.clone(),
            event_fanout: spec.event_fanout,
        });
    }
    if spec.domain_count > 1 {
        builder = builder.domain(RuntimeDomainB {
            counters: handle.clone(),
        });
    }
    if spec.domain_count > 2 {
        builder = builder.domain(RuntimeDomainC {
            counters: handle.clone(),
        });
    }
    if spec.domain_count > 3 {
        builder = builder.domain(RuntimeDomainD {
            counters: handle.clone(),
        });
    }
    if spec.event_fanout > 0 {
        builder = install_event_handlers(builder, Arc::clone(&counters));
    }

    let mut world = builder.build();
    populate_spec_entities(&mut world, spec);
    (world, counters)
}

pub fn build_synthetic_world(spec: &WorkloadSpec) -> (World, Arc<Mutex<BenchCounters>>) {
    let counters = Arc::new(Mutex::new(BenchCounters::default()));
    let handle = CounterHandle::new(Arc::clone(&counters));
    let mut builder = World::builder().domain(MotionDomain {
        counters: handle.clone(),
        event_fanout: if spec.kind == WorkloadKind::MotionOnly {
            0
        } else {
            spec.event_fanout
        },
    });

    if matches!(
        spec.kind,
        WorkloadKind::MotionDetection
            | WorkloadKind::MotionDetectionCombat
            | WorkloadKind::CombatLifecycleChurn
    ) {
        builder = builder.domain(DetectionDomain {
            counters: handle.clone(),
        });
    }

    if matches!(
        spec.kind,
        WorkloadKind::MotionDetectionCombat | WorkloadKind::CombatLifecycleChurn
    ) {
        builder = builder.domain(CombatDomain {
            counters: handle.clone(),
        });
    }

    if spec.kind == WorkloadKind::CombatLifecycleChurn {
        builder = builder.domain(LifecycleDomain {
            counters: handle.clone(),
            churn_ratio_percent: spec.churn_ratio_percent,
        });
    }

    if spec.event_fanout > 0 {
        builder = install_event_handlers(builder, Arc::clone(&counters));
    }

    let mut world = builder.build();
    populate_spec_entities(&mut world, spec);
    (world, counters)
}

pub fn run_observed_steps(spec: &WorkloadSpec) -> BenchObservation {
    let (mut world, counters) = build_world_for_spec(spec);
    for _ in 0..spec.steps {
        world.step(0.016);
    }

    let mut counters = counters.lock().unwrap().clone();
    if spec.kind == WorkloadKind::LifecycleChurn {
        let entity_churn_count = counted_entity_churn_per_step(spec) * spec.steps;
        counters.spawns += entity_churn_count as u64;
        counters.destroys += entity_churn_count as u64;
    }
    BenchObservation {
        steps: spec.steps,
        entity_count: world.entity_count(),
        events: counters.events,
        reactions: counters.reactions,
        observers: counters.observers,
        spawns: counters.spawns,
        destroys: counters.destroys,
        domain_computes: counters.domain_computes,
        determinism_hash: determinism_hash(spec, &world, &counters),
    }
}

fn counted_entity_churn_per_step(spec: &WorkloadSpec) -> usize {
    if spec.churn_ratio_percent == 0 {
        return 0;
    }
    (0..spec.entity_count)
        .filter(|index| should_apply(*index, spec.churn_ratio_percent, spec.seed))
        .count()
}

fn populate_spec_entities(world: &mut World, spec: &WorkloadSpec) {
    match spec.kind {
        WorkloadKind::DirtyIntent => {
            for index in 0..spec.entity_count {
                if should_apply(index, spec.dirty_ratio_percent, spec.seed) {
                    world.spawn_with::<DirtyIntentEntity>(seeded_bundle(index, spec.seed));
                } else {
                    world.spawn_with::<BenchEntity>(seeded_bundle(index, spec.seed));
                }
            }
        }
        WorkloadKind::LifecycleChurn => {
            for index in 0..spec.entity_count {
                if should_apply(index, spec.churn_ratio_percent, spec.seed) {
                    world.spawn_with::<LifecycleChurnEntity>(seeded_bundle(index, spec.seed));
                } else {
                    world.spawn_with::<BenchEntity>(seeded_bundle(index, spec.seed));
                }
            }
        }
        _ => {
            for index in 0..spec.entity_count {
                world.spawn_with::<BenchEntity>(seeded_bundle(index, spec.seed));
            }
        }
    }
}

fn seeded_bundle(
    index: usize,
    seed: u64,
) -> (
    BenchIntent,
    BenchPos,
    BenchVel,
    BenchHealth,
    BenchDetection,
    BenchCombatScore,
) {
    let base = seeded_value(index, seed);
    (
        BenchIntent(base % 11.0),
        BenchPos(base),
        BenchVel(1.0 + (base % 5.0)),
        BenchHealth(100.0 - (base % 25.0)),
        BenchDetection(0.0),
        BenchCombatScore(0.0),
    )
}

fn seeded_value(index: usize, seed: u64) -> f64 {
    let value = ((index as u64 + 1).wrapping_mul(1_103_515_245) ^ seed) % 10_000;
    value as f64 / 10.0
}

fn should_apply(index: usize, percent: usize, seed: u64) -> bool {
    if percent == 0 {
        return false;
    }
    if percent >= 100 {
        return true;
    }
    let bucket = ((index as u64).wrapping_mul(97).wrapping_add(seed)) % 100;
    bucket < percent as u64
}

fn determinism_hash(spec: &WorkloadSpec, world: &World, counters: &BenchCounters) -> u64 {
    let mut hasher = DefaultHasher::new();
    spec.name.hash(&mut hasher);
    spec.kind.hash(&mut hasher);
    spec.entity_count.hash(&mut hasher);
    spec.domain_count.hash(&mut hasher);
    spec.component_type_count.hash(&mut hasher);
    spec.event_fanout.hash(&mut hasher);
    spec.dirty_ratio_percent.hash(&mut hasher);
    spec.churn_ratio_percent.hash(&mut hasher);
    spec.steps.hash(&mut hasher);
    spec.seed.hash(&mut hasher);
    world.entity_count().hash(&mut hasher);
    counters.events.hash(&mut hasher);
    counters.reactions.hash(&mut hasher);
    counters.observers.hash(&mut hasher);
    counters.spawns.hash(&mut hasher);
    counters.destroys.hash(&mut hasher);
    counters.domain_computes.hash(&mut hasher);
    counters.reaction_payload_sum.hash(&mut hasher);
    counters.observer_payload_sum.hash(&mut hasher);

    let mut ids: Vec<_> = world.iter_entities::<BenchPos>().collect();
    ids.sort_unstable();
    for id in ids.into_iter().take(128) {
        id.raw().hash(&mut hasher);
        if let Some(pos) = world.get::<BenchPos>(id) {
            pos.0.to_bits().hash(&mut hasher);
        }
        if let Some(intent) = world.get::<BenchIntent>(id) {
            intent.0.to_bits().hash(&mut hasher);
        }
        if let Some(health) = world.get::<BenchHealth>(id) {
            health.0.to_bits().hash(&mut hasher);
        }
    }

    hasher.finish()
}

struct RuntimeDomainA {
    counters: CounterHandle,
    event_fanout: usize,
}

impl Domain for RuntimeDomainA {
    type Writes = duan_runtime::component_set!(BenchMetricA);
    type Reads = duan_runtime::component_set!(BenchPos, BenchIntent);
    type After = duan_runtime::domain_set!();

    fn compute(&mut self, ctx: &mut DomainContext<Self>, delta_time: f64) {
        self.counters.bump_domain();
        let updates: Vec<_> = ctx
            .each2::<BenchPos, BenchIntent>()
            .map(|(id, pos, intent)| (id, (pos.0 + intent.0) * delta_time))
            .collect();
        for (id, value) in updates {
            if let Some(metric) = ctx.get_mut::<BenchMetricA>(id) {
                metric.0 += value;
            }
        }
        for _ in 0..self.event_fanout {
            let sequence = self.counters.emit_event();
            ctx.emit(BenchEvent { sequence });
        }
    }
}

struct RuntimeDomainB {
    counters: CounterHandle,
}

impl Domain for RuntimeDomainB {
    type Writes = duan_runtime::component_set!(BenchMetricB);
    type Reads = duan_runtime::component_set!(BenchPos);
    type After = duan_runtime::domain_set!(RuntimeDomainA);

    fn compute(&mut self, ctx: &mut DomainContext<Self>, delta_time: f64) {
        self.counters.bump_domain();
        let ids: Vec<_> = ctx.entities::<BenchPos>().collect();
        for id in ids {
            if let Some(metric) = ctx.get_mut::<BenchMetricB>(id) {
                metric.0 += delta_time;
            }
        }
    }
}

struct RuntimeDomainC {
    counters: CounterHandle,
}

impl Domain for RuntimeDomainC {
    type Writes = duan_runtime::component_set!(BenchMetricC);
    type Reads = duan_runtime::component_set!(BenchPos);
    type After = duan_runtime::domain_set!(RuntimeDomainB);

    fn compute(&mut self, ctx: &mut DomainContext<Self>, delta_time: f64) {
        self.counters.bump_domain();
        let ids: Vec<_> = ctx.entities::<BenchPos>().collect();
        for id in ids {
            if let Some(metric) = ctx.get_mut::<BenchMetricC>(id) {
                metric.0 += delta_time;
            }
        }
    }
}

struct RuntimeDomainD {
    counters: CounterHandle,
}

impl Domain for RuntimeDomainD {
    type Writes = duan_runtime::component_set!(BenchMetricD);
    type Reads = duan_runtime::component_set!(BenchPos);
    type After = duan_runtime::domain_set!(RuntimeDomainC);

    fn compute(&mut self, ctx: &mut DomainContext<Self>, delta_time: f64) {
        self.counters.bump_domain();
        let ids: Vec<_> = ctx.entities::<BenchPos>().collect();
        for id in ids {
            if let Some(metric) = ctx.get_mut::<BenchMetricD>(id) {
                metric.0 += delta_time;
            }
        }
    }
}

struct MotionDomain {
    counters: CounterHandle,
    event_fanout: usize,
}

impl Domain for MotionDomain {
    type Writes = duan_runtime::component_set!(BenchPos);
    type Reads = duan_runtime::component_set!(BenchPos, BenchVel, BenchIntent);
    type After = duan_runtime::domain_set!();

    fn compute(&mut self, ctx: &mut DomainContext<Self>, delta_time: f64) {
        self.counters.bump_domain();
        let updates: Vec<_> = ctx
            .each3::<BenchPos, BenchVel, BenchIntent>()
            .map(|(id, pos, vel, intent)| (id, pos.0 + (vel.0 + intent.0) * delta_time))
            .collect();
        for (id, next_pos) in updates {
            if let Some(pos) = ctx.get_mut::<BenchPos>(id) {
                pos.0 = next_pos;
            }
        }
        for _ in 0..self.event_fanout {
            let sequence = self.counters.emit_event();
            ctx.emit(BenchEvent { sequence });
        }
    }
}

struct DetectionDomain {
    counters: CounterHandle,
}

impl Domain for DetectionDomain {
    type Writes = duan_runtime::component_set!(BenchDetection);
    type Reads = duan_runtime::component_set!(BenchPos);
    type After = duan_runtime::domain_set!(MotionDomain);

    fn compute(&mut self, ctx: &mut DomainContext<Self>, _delta_time: f64) {
        self.counters.bump_domain();
        let updates: Vec<_> = ctx
            .each::<BenchPos>()
            .map(|(id, pos)| (id, (pos.0.sin().abs() * 1000.0).round()))
            .collect();
        for (id, signal) in updates {
            if let Some(detection) = ctx.get_mut::<BenchDetection>(id) {
                detection.0 = signal;
            }
        }
    }
}

struct CombatDomain {
    counters: CounterHandle,
}

impl Domain for CombatDomain {
    type Writes = duan_runtime::component_set!(BenchCombatScore, BenchHealth);
    type Reads = duan_runtime::component_set!(BenchDetection, BenchHealth);
    type After = duan_runtime::domain_set!(DetectionDomain);

    fn compute(&mut self, ctx: &mut DomainContext<Self>, delta_time: f64) {
        self.counters.bump_domain();
        let updates: Vec<_> = ctx
            .each2::<BenchDetection, BenchHealth>()
            .map(|(id, detection, health)| {
                let pressure = detection.0 * delta_time;
                (id, pressure, (health.0 - pressure * 0.001).max(0.0))
            })
            .collect();
        for (id, score, health_value) in updates {
            if let Some((combat, health)) = ctx.get_pair_mut::<BenchCombatScore, BenchHealth>(id) {
                combat.0 = score;
                health.0 = health_value;
            }
        }
    }
}

struct LifecycleDomain {
    counters: CounterHandle,
    churn_ratio_percent: usize,
}

impl Domain for LifecycleDomain {
    type Writes = duan_runtime::component_set!(BenchLifecycleScore);
    type Reads = duan_runtime::component_set!(BenchCombatScore, BenchPos);
    type After = duan_runtime::domain_set!(CombatDomain);

    fn compute(&mut self, ctx: &mut DomainContext<Self>, delta_time: f64) {
        self.counters.bump_domain();
        let ids: Vec<_> = ctx.entities::<BenchPos>().collect();
        let churn_count = churn_count(ids.len(), self.churn_ratio_percent);
        for id in ids.iter().copied().take(churn_count) {
            if let Some(score) = ctx.get_mut::<BenchLifecycleScore>(id) {
                score.0 += delta_time;
            }
            ctx.spawn::<BenchEntity>();
            ctx.destroy(id);
        }
        self.counters.count_spawn_destroy(churn_count);
    }
}

fn churn_count(entity_count: usize, percent: usize) -> usize {
    if percent == 0 || entity_count == 0 {
        return 0;
    }
    let count = entity_count.saturating_mul(percent).div_ceil(100);
    count.max(1)
}
