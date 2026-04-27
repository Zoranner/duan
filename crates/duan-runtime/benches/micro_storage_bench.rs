use criterion::{black_box, criterion_group, criterion_main, Criterion};
use duan::{EntityId, Storage};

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

fn bench_storage_insert_get(c: &mut Criterion) {
    write_storage_report();
    c.bench_function("micro_storage_insert_get_10k", |b| {
        b.iter(|| {
            let mut storage = Storage::new();
            for index in 0..10_000 {
                let id = make_id(index);
                storage.insert(id, BenchPos(index as f64));
                black_box(storage.get::<BenchPos>(id));
            }
        });
    });
}

fn bench_storage_iter(c: &mut Criterion) {
    c.bench_function("micro_storage_iter_10k", |b| {
        let storage = seeded_storage(10_000);
        b.iter(|| {
            let total: f64 = storage.iter::<BenchPos>().map(|(_, pos)| pos.0).sum();
            black_box(total);
        });
    });
}

fn bench_storage_freeze(c: &mut Criterion) {
    c.bench_function("micro_storage_freeze_visible_10k", |b| {
        let storage = seeded_storage(10_000);
        b.iter(|| {
            black_box(storage.freeze_visible());
        });
    });
}

criterion_group!(
    micro_storage,
    bench_storage_insert_get,
    bench_storage_iter,
    bench_storage_freeze
);
criterion_main!(micro_storage);
