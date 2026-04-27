use criterion::{criterion_group, criterion_main, Criterion};

mod support;

use support::domains::{build_synthetic_world, run_observed_steps};
use support::report::{BenchReportRow, ReportWriter};
use support::workloads::synthetic_workloads;

fn write_synthetic_report(workloads: &[support::workloads::WorkloadSpec]) {
    let rows: Vec<_> = workloads
        .iter()
        .map(|spec| BenchReportRow {
            bench: "synthetic_pipeline",
            workload: spec.name,
            observation: run_observed_steps(spec),
        })
        .collect();

    ReportWriter::new("target/duan-bench")
        .write("synthetic pipeline workload observations", &rows)
        .expect("write synthetic benchmark report");
}

fn bench_synthetic_pipeline(c: &mut Criterion) {
    let workloads = synthetic_workloads();

    let mut group = c.benchmark_group("synthetic_pipeline");
    for spec in workloads.iter().copied() {
        group.bench_function(spec.name, |b| {
            let (mut world, _counters) = build_synthetic_world(&spec);
            b.iter(|| {
                world.step(0.016);
            });
        });
    }
    group.finish();
    write_synthetic_report(&workloads);
}

criterion_group!(synthetic_pipeline, bench_synthetic_pipeline);
criterion_main!(synthetic_pipeline);
