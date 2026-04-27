#[path = "../benches/support/mod.rs"]
mod support;

use support::domains::run_observed_steps;
use support::report::{BenchObservation, BenchReportRow, ReportWriter};
use support::workloads::{WorkloadKind, WorkloadSpec};

#[test]
fn benchmark_support_hash_is_stable_for_same_seed() {
    let spec = WorkloadSpec {
        name: "stable-hash",
        kind: WorkloadKind::DirtyIntent,
        entity_count: 256,
        domain_count: 1,
        component_type_count: 3,
        event_fanout: 0,
        dirty_ratio_percent: 100,
        churn_ratio_percent: 0,
        steps: 8,
        seed: 42,
    };

    let first = run_observed_steps(&spec);
    let second = run_observed_steps(&spec);

    assert_eq!(first.determinism_hash, second.determinism_hash);
    assert_eq!(first.entity_count, second.entity_count);
}

#[test]
fn benchmark_support_counters_follow_workload_parameters() {
    let quiet = WorkloadSpec {
        name: "quiet",
        kind: WorkloadKind::EventFanout,
        entity_count: 128,
        domain_count: 1,
        component_type_count: 3,
        event_fanout: 0,
        dirty_ratio_percent: 0,
        churn_ratio_percent: 0,
        steps: 4,
        seed: 7,
    };
    let noisy = WorkloadSpec {
        name: "noisy",
        event_fanout: 8,
        ..quiet
    };

    let quiet_observation = run_observed_steps(&quiet);
    let noisy_observation = run_observed_steps(&noisy);

    assert_eq!(quiet_observation.events, 0);
    assert!(noisy_observation.events > quiet_observation.events);
    assert_eq!(noisy_observation.reactions, noisy_observation.events);
    assert_eq!(noisy_observation.observers, noisy_observation.events);
}

#[test]
fn benchmark_support_report_writer_emits_markdown_and_csv() {
    let temp = std::env::temp_dir().join(format!("duan-bench-report-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&temp);

    let writer = ReportWriter::new(&temp);
    writer
        .write(
            "benchmark support smoke",
            &[BenchReportRow {
                bench: "runtime_world",
                workload: "smoke",
                observation: BenchObservation {
                    steps: 2,
                    entity_count: 10,
                    events: 3,
                    reactions: 3,
                    observers: 3,
                    spawns: 1,
                    destroys: 1,
                    domain_computes: 2,
                    determinism_hash: 123,
                },
            }],
        )
        .expect("report writer should emit files");

    let markdown = std::fs::read_to_string(temp.join("report.md")).unwrap();
    let csv = std::fs::read_to_string(temp.join("benchmark-results.csv")).unwrap();

    assert!(markdown.contains("benchmark support smoke"));
    assert!(markdown.contains("runtime_world"));
    assert!(csv.contains("bench,workload,steps,entities,events"));

    let _ = std::fs::remove_dir_all(&temp);
}

#[test]
fn benchmark_support_catalogs_cover_runtime_and_synthetic_layers() {
    let runtime = support::workloads::runtime_workloads();
    let synthetic = support::workloads::synthetic_workloads();

    assert!(runtime.iter().any(|spec| spec.name == "10k_entities"));
    assert!(synthetic
        .iter()
        .any(|spec| spec.name == "motion_detection_combat"));

    let mut world = duan::World::new();
    support::entities::populate(&mut world, 0);
    support::entities::populate_dirty_intent(&mut world, 0);
    support::entities::populate_lifecycle_churn(&mut world, 0);
}
