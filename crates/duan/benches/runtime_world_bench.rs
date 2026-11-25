use criterion::{criterion_group, criterion_main, Criterion};

mod support;

use support::domains::{build_world_for_spec, run_observed_steps};
use support::report::{BenchReportRow, ReportWriter};
use support::workloads::runtime_workloads;

fn write_runtime_report(workloads: &[support::workloads::WorkloadSpec]) {
    let rows: Vec<_> = workloads
        .iter()
        .map(|spec| BenchReportRow {
            bench: "runtime_world",
            workload: spec.name,
            observation: run_observed_steps(spec),
        })
        .collect();

    ReportWriter::new("target/duan-bench")
        .write("runtime world workload observations", &rows)
        .expect("write runtime benchmark report");
}

fn bench_runtime_world(c: &mut Criterion) {
    let workloads = runtime_workloads();

    let mut group = c.benchmark_group("runtime_world");
    for spec in workloads.iter().copied() {
        group.bench_function(spec.name, |b| {
            let (mut world, _counters) = build_world_for_spec(&spec);
            b.iter(|| {
                world.step(0.016);
            });
        });
    }
    group.finish();
    write_runtime_report(&workloads);
}

criterion_group!(runtime_world, bench_runtime_world);
criterion_main!(runtime_world);
