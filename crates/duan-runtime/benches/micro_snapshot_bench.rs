use std::sync::Arc;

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

fn write_snapshot_report() {
    let rows = [BenchReportRow {
        bench: "micro_snapshot",
        workload: "freeze_visible_overlay",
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
        .write("micro snapshot primitive observations", &rows)
        .expect("write snapshot benchmark report");
}

fn bench_snapshot_clean_overlay(c: &mut Criterion) {
    write_snapshot_report();
    c.bench_function("micro_snapshot_clean_overlay_10k", |b| {
        let storage = seeded_storage(10_000);
        let stable = Arc::new(storage.freeze_visible());
        b.iter(|| {
            let overlay = storage.freeze_visible_overlay(&stable, storage.dirty_visible_types());
            black_box(overlay);
        });
    });
}

fn bench_snapshot_dirty_overlay(c: &mut Criterion) {
    c.bench_function("micro_snapshot_dirty_overlay_10k", |b| {
        let mut storage = seeded_storage(10_000);
        let stable = Arc::new(storage.freeze_visible());
        storage.clear_dirty_visible();
        for index in 0..1_000 {
            let id = make_id(index);
            storage.get_mut::<BenchPos>(id).unwrap().0 += 1.0;
        }
        let dirty = storage.dirty_visible_types().clone();
        b.iter(|| {
            let overlay = storage.freeze_visible_overlay(&stable, &dirty);
            black_box(overlay);
        });
    });
}

criterion_group!(
    micro_snapshot,
    bench_snapshot_clean_overlay,
    bench_snapshot_dirty_overlay
);
criterion_main!(micro_snapshot);
