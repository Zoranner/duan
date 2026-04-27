use criterion::{criterion_group, criterion_main, Criterion};

mod support;

use support::domains::{build_runtime_world, run_observed_steps};
use support::report::{BenchReportRow, ReportWriter};
use support::workloads::{WorkloadKind, WorkloadSpec};

fn command_spec(churn_ratio_percent: usize) -> WorkloadSpec {
    let name = match churn_ratio_percent {
        1 => "churn_ratio_1",
        10 => "churn_ratio_10",
        100 => "churn_ratio_100",
        _ => "churn_ratio_custom",
    };
    WorkloadSpec {
        name,
        kind: WorkloadKind::LifecycleChurn,
        entity_count: 10_000,
        domain_count: 1,
        component_type_count: 3,
        event_fanout: 0,
        dirty_ratio_percent: 0,
        churn_ratio_percent,
        steps: 16,
        seed: 31,
    }
}

fn write_command_report(specs: &[WorkloadSpec]) {
    let rows: Vec<_> = specs
        .iter()
        .map(|spec| BenchReportRow {
            bench: "micro_command",
            workload: spec.name,
            observation: run_observed_steps(spec),
        })
        .collect();
    ReportWriter::new("target/duan-bench")
        .write("micro command commit observations", &rows)
        .expect("write command benchmark report");
}

fn bench_command_commit(c: &mut Criterion) {
    let specs = [command_spec(1), command_spec(10), command_spec(100)];

    let mut group = c.benchmark_group("micro_command");
    for spec in specs {
        group.bench_function(format!("churn_ratio_{}", spec.churn_ratio_percent), |b| {
            let (mut world, _counters) = build_runtime_world(&spec);
            b.iter(|| {
                world.step(0.016);
            });
        });
    }
    group.finish();
    write_command_report(&specs);
}

criterion_group!(micro_command, bench_command_commit);
criterion_main!(micro_command);
