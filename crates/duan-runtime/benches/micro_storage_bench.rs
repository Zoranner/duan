use criterion::{black_box, criterion_group, criterion_main, Criterion};
use duan_runtime::{EntityId, Storage};

mod support;

use support::components::{BenchIntent, BenchPos, BenchVel};
use support::report::{BenchObservation, BenchReportRow, ReportWriter};

fn make_id(index: u32) -> EntityId {
    EntityId::new(0, 0, index + 1)
}

fn seeded_storage(count: u32) -> Storage {
    let mut storage = Storage::new();
    for index in 0..count {
        let id = make_id(index);
        storage.insert(id, BenchIntent(index as f64));
        storage.insert(id, BenchPos(index as f64));
        storage.insert(id, BenchVel(1.0));
    }
    storage.clear_dirty_visible();
    storage
}

fn write_storage_report() {
    let rows = [BenchReportRow {
        bench: "micro_storage",
        workload: "insert_get_iter_freeze",
        observation: BenchObservation {
            steps: 0,
            entity_count: 10_000,
            events: 0,
            reactions: 0,
            observers: 0,
            spawns: 0,
            destroys: 0,
            domain_computes: 0,
            determinism_hash: 0,
        },
    }];
    ReportWriter::new("target/duan-bench")
        .write("micro storage primitive observations", &rows)
        .expect("write storage benchmark report");
}

fn bench_storage(c: &mut Criterion) {
    let mut group = c.benchmark_group("micro_storage");
    group.bench_function("insert_get_10k", |b| {
        b.iter(|| {
            let mut storage = Storage::new();
            for index in 0..10_000 {
                let id = make_id(index);
                storage.insert(id, BenchPos(index as f64));
                black_box(storage.get::<BenchPos>(id));
            }
        });
    });
    group.bench_function("iter_10k", |b| {
        let storage = seeded_storage(10_000);
        b.iter(|| {
            let total: f64 = storage.iter::<BenchPos>().map(|(_, pos)| pos.0).sum();
            black_box(total);
        });
    });
    group.bench_function("freeze_visible_10k", |b| {
        let storage = seeded_storage(10_000);
        b.iter(|| {
            black_box(storage.freeze_visible());
        });
    });
    group.finish();
    write_storage_report();
}

criterion_group!(micro_storage, bench_storage);
criterion_main!(micro_storage);
