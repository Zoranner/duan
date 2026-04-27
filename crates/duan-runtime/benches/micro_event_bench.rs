use criterion::{criterion_group, criterion_main, Criterion};

mod support;

use support::domains::{build_runtime_world, run_observed_steps};
use support::report::{BenchReportRow, ReportWriter};
use support::workloads::{WorkloadKind, WorkloadSpec};

fn event_spec(event_fanout: usize) -> WorkloadSpec {
    let name = match event_fanout {
        1 => "event_fanout_1",
        8 => "event_fanout_8",
        32 => "event_fanout_32",
        _ => "event_fanout_custom",
    };
    WorkloadSpec {
        name,
        kind: WorkloadKind::EventFanout,
        entity_count: 1_000,
        domain_count: 1,
        component_type_count: 3,
        event_fanout,
        dirty_ratio_percent: 0,
        churn_ratio_percent: 0,
        steps: 16,
        seed: 21,
    }
}

fn write_event_report(specs: &[WorkloadSpec]) {
    let rows: Vec<_> = specs
        .iter()
        .map(|spec| BenchReportRow {
            bench: "micro_event",
            workload: spec.name,
            observation: run_observed_steps(spec),
        })
        .collect();
    ReportWriter::new("target/duan-bench")
        .write("micro event dispatch observations", &rows)
        .expect("write event benchmark report");
}

fn bench_event_dispatch(c: &mut Criterion) {
    let specs = [event_spec(1), event_spec(8), event_spec(32)];

    let mut group = c.benchmark_group("micro_event");
    for spec in specs {
        group.bench_function(format!("event_fanout_{}", spec.event_fanout), |b| {
            let (mut world, _counters) = build_runtime_world(&spec);
            b.iter(|| {
                world.step(0.016);
            });
        });
    }
    group.finish();
    write_event_report(&specs);
}

criterion_group!(micro_event, bench_event_dispatch);
criterion_main!(micro_event);
