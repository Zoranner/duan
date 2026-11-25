use duan_runtime::prelude::*;
use duan_runtime::WorldBuildError;

#[derive(Clone)]
struct SharedReality;
duan_runtime::reality!(SharedReality);

struct WriterA;

impl Domain for WriterA {
    type Writes = duan_runtime::component_set!(SharedReality);
    type Reads = duan_runtime::component_set!();
    type After = duan_runtime::domain_set!();

    fn compute(&mut self, _ctx: &mut DomainContext<Self>, _delta_time: f64) {}
}

struct WriterB;

impl Domain for WriterB {
    type Writes = duan_runtime::component_set!(SharedReality);
    type Reads = duan_runtime::component_set!();
    type After = duan_runtime::domain_set!();

    fn compute(&mut self, _ctx: &mut DomainContext<Self>, _delta_time: f64) {}
}

struct CycleA;

impl Domain for CycleA {
    type Writes = duan_runtime::component_set!();
    type Reads = duan_runtime::component_set!();
    type After = duan_runtime::domain_set!(CycleB);

    fn compute(&mut self, _ctx: &mut DomainContext<Self>, _delta_time: f64) {}
}

struct CycleB;

impl Domain for CycleB {
    type Writes = duan_runtime::component_set!();
    type Reads = duan_runtime::component_set!();
    type After = duan_runtime::domain_set!(CycleA);

    fn compute(&mut self, _ctx: &mut DomainContext<Self>, _delta_time: f64) {}
}

#[test]
fn try_build_returns_structured_error_for_duplicate_domain_writes() {
    let result = World::builder().domain(WriterA).domain(WriterB).try_build();

    match result {
        Err(WorldBuildError::WriteConflict {
            writer_index: 1,
            previous_writer_index: 0,
            ..
        }) => {}
        _ => panic!("duplicate writes should be reported as a build error"),
    }
}

#[test]
fn try_build_returns_structured_error_for_dependency_cycle() {
    let result = World::builder().domain(CycleA).domain(CycleB).try_build();

    match result {
        Err(WorldBuildError::DependencyCycle {
            domain_count: 2,
            sorted_count: 0,
        }) => {}
        _ => panic!("dependency cycle should be reported as a build error"),
    }
}

#[test]
#[should_panic(expected = "写入冲突")]
fn build_keeps_panic_on_error_behavior() {
    let _world = World::builder().domain(WriterA).domain(WriterB).build();
}
