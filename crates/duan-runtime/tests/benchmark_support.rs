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
fn benchmark_support_counts_entity_lifecycle_churn_commands() {
    let spec = WorkloadSpec {
        name: "churn-counter",
        kind: WorkloadKind::LifecycleChurn,
        entity_count: 100,
        domain_count: 1,
        component_type_count: 3,
        event_fanout: 0,
        dirty_ratio_percent: 0,
        churn_ratio_percent: 10,
        steps: 3,
        seed: 9,
    };

    let observation = run_observed_steps(&spec);

    assert_eq!(observation.spawns, 30);
    assert_eq!(observation.destroys, 30);
    assert_eq!(observation.entity_count, 100);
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
fn benchmark_support_report_writer_merges_multiple_bench_writes() {
    let temp = std::env::temp_dir().join(format!(
        "duan-bench-report-merge-test-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&temp);

    let writer = ReportWriter::new(&temp);
    writer
        .write(
            "runtime smoke",
            &[BenchReportRow {
                bench: "runtime_world",
                workload: "empty",
                observation: BenchObservation {
                    steps: 1,
                    entity_count: 0,
                    events: 0,
                    reactions: 0,
                    observers: 0,
                    spawns: 0,
                    destroys: 0,
                    domain_computes: 0,
                    determinism_hash: 1,
                },
            }],
        )
        .unwrap();
    writer
        .write(
            "synthetic smoke",
            &[BenchReportRow {
                bench: "synthetic_pipeline",
                workload: "motion_only",
                observation: BenchObservation {
                    steps: 1,
                    entity_count: 10,
                    events: 0,
                    reactions: 0,
                    observers: 0,
                    spawns: 0,
                    destroys: 0,
                    domain_computes: 1,
                    determinism_hash: 2,
                },
            }],
        )
        .unwrap();

    let markdown = std::fs::read_to_string(temp.join("report.md")).unwrap();
    let aggregate_csv = std::fs::read_to_string(temp.join("benchmark-results.csv")).unwrap();
    let runtime_csv = std::fs::read_to_string(temp.join("runtime_world.csv")).unwrap();
    let synthetic_csv = std::fs::read_to_string(temp.join("synthetic_pipeline.csv")).unwrap();

    assert!(markdown.contains("runtime_world"));
    assert!(markdown.contains("synthetic_pipeline"));
    assert!(aggregate_csv.contains("runtime_world,empty"));
    assert!(aggregate_csv.contains("synthetic_pipeline,motion_only"));
    assert!(runtime_csv.contains("runtime_world,empty"));
    assert!(synthetic_csv.contains("synthetic_pipeline,motion_only"));

    let _ = std::fs::remove_dir_all(&temp);
}

#[test]
fn benchmark_support_report_writer_includes_criterion_estimates() {
    let temp = std::env::temp_dir().join(format!(
        "duan-bench-report-criterion-test-{}",
        std::process::id()
    ));
    let criterion = temp.join("criterion");
    let estimate_dir = criterion.join("runtime_world").join("empty").join("new");
    let _ = std::fs::remove_dir_all(&temp);
    std::fs::create_dir_all(&estimate_dir).unwrap();
    std::fs::write(
        estimate_dir.join("estimates.json"),
        r#"{"mean":{"point_estimate":1234.0,"confidence_interval":{"lower_bound":1000.0,"upper_bound":1500.0}}}"#,
    )
    .unwrap();
    let stale_dir = criterion.join("old_bench").join("new");
    std::fs::create_dir_all(&stale_dir).unwrap();
    std::fs::write(
        stale_dir.join("estimates.json"),
        r#"{"mean":{"point_estimate":9999.0,"confidence_interval":{"lower_bound":9000.0,"upper_bound":10000.0}}}"#,
    )
    .unwrap();

    let writer = ReportWriter::new(temp.join("duan-bench")).with_criterion_root(&criterion);
    writer
        .write(
            "criterion smoke",
            &[BenchReportRow {
                bench: "runtime_world",
                workload: "empty",
                observation: BenchObservation {
                    steps: 1,
                    entity_count: 0,
                    events: 0,
                    reactions: 0,
                    observers: 0,
                    spawns: 0,
                    destroys: 0,
                    domain_computes: 0,
                    determinism_hash: 1,
                },
            }],
        )
        .unwrap();

    let markdown = std::fs::read_to_string(temp.join("duan-bench").join("report.md")).unwrap();
    let criterion_csv =
        std::fs::read_to_string(temp.join("duan-bench").join("criterion-results.csv")).unwrap();

    assert!(markdown.contains("Criterion Timing Estimates"));
    assert!(markdown.contains("runtime_world/empty"));
    assert!(!markdown.contains("old_bench"));
    assert!(criterion_csv.contains("criterion_id,mean_ns,lower_ns,upper_ns"));
    assert!(criterion_csv.contains("runtime_world/empty,1234"));
    assert!(!criterion_csv.contains("old_bench"));

    let _ = std::fs::remove_dir_all(&temp);
}

#[test]
fn benchmark_support_catalogs_cover_runtime_and_synthetic_layers() {
    let runtime = support::workloads::runtime_workloads();
    let synthetic = support::workloads::synthetic_workloads();

    assert!(runtime.iter().any(|spec| spec.name == "10k_entities"));
    assert!(runtime.iter().any(|spec| spec.name == "entity_scale_1k"));
    assert!(runtime.iter().any(|spec| spec.name == "entity_scale_25k"));
    assert!(runtime.iter().any(|spec| spec.name == "dirty_ratio_10"));
    assert!(runtime.iter().any(|spec| spec.name == "event_fanout_32"));
    assert!(runtime.iter().any(|spec| spec.name == "domain_count_4"));
    assert!(runtime.iter().any(|spec| spec.name == "churn_ratio_10"));
    assert!(synthetic
        .iter()
        .any(|spec| spec.name == "motion_detection_combat"));
    assert!(synthetic.iter().any(|spec| spec.name == "pipeline_1k"));
    assert!(synthetic.iter().any(|spec| spec.name == "pipeline_10k"));

    let mut world = duan_runtime::World::new();
    support::entities::populate(&mut world, 0);
    support::entities::populate_dirty_intent(&mut world, 0);
    support::entities::populate_lifecycle_churn(&mut world, 0);
}
