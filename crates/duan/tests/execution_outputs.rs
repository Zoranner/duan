use std::collections::BTreeMap;
use std::path::Path;

use duan::execution::{resolve_output_path, Executor};
use duan::packages::{FactoryRegistry, ProjectionRegistry, Registry};
use duan::scenario::{Manifest, OutputSpec, RunOptions, Scenario};

fn manifest(outputs: Option<OutputSpec>) -> Manifest {
    Manifest {
        scenario: Scenario {
            id: "test_scenario".to_owned(),
            package: "test-scenario".to_owned(),
            name: None,
            description: None,
        },
        packages: Vec::new(),
        domains: Vec::new(),
        reactions: Vec::new(),
        entities: Vec::new(),
        run: Some(RunOptions {
            delta_time: Some(0.5),
            max_time: None,
            steps: Some(2),
            seed: None,
            output_dir: None,
            options: BTreeMap::new(),
        }),
        outputs,
        experiments: Vec::new(),
    }
}

fn output_map(prefix: &str) -> OutputSpec {
    OutputSpec::Map(BTreeMap::from([
        ("frames".to_owned(), format!("{prefix}/frames.jsonl")),
        ("events".to_owned(), format!("{prefix}/events.jsonl")),
        ("metrics".to_owned(), format!("{prefix}/metrics.json")),
    ]))
}

#[test]
fn resolves_relative_output_paths_under_the_scenario() {
    let scenario = Path::new("E:/worlds/demo/scenario.duan");

    let resolved = resolve_output_path(scenario, "runs/frames.jsonl").expect("relative path");

    assert_eq!(resolved, Path::new("E:/worlds/demo/runs/frames.jsonl"));
}

#[test]
fn rejects_parent_escape_and_absolute_output_paths() {
    let scenario = Path::new("E:/worlds/demo/scenario.duan");

    assert!(resolve_output_path(scenario, "../escape.jsonl").is_err());
    assert!(resolve_output_path(scenario, "E:/escape.jsonl").is_err());
}

#[test]
fn writes_frames_events_and_metrics() {
    let dir = std::env::temp_dir().join(format!("duan-output-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let scenario_path = dir.join("scenario.duan");
    let manifest = manifest(Some(output_map("runs")));

    let report = Executor::new(Registry::new())
        .execute_recorded(
            &manifest,
            &scenario_path,
            &FactoryRegistry::new(),
            &ProjectionRegistry::new(),
        )
        .expect("recorded execution");

    assert_eq!(report.executed_steps, 2);
    assert_eq!(report.simulated_time, 1.0);

    let frames = std::fs::read_to_string(dir.join("runs/frames.jsonl")).expect("frames output");
    let frames: Vec<_> = frames.lines().collect();
    assert_eq!(frames.len(), 3);
    assert!(frames[0].contains("\"step\":0"));
    assert!(frames[2].contains("\"step\":2"));

    let events = std::fs::read_to_string(dir.join("runs/events.jsonl")).expect("events output");
    assert!(events.is_empty());

    let metrics = std::fs::read_to_string(dir.join("runs/metrics.json")).expect("metrics output");
    assert!(metrics.contains("\"scenario_id\": \"test_scenario\""));
    assert!(metrics.contains("\"executed_steps\": 2"));
    assert!(metrics.contains("\"format_version\": 1"));

    std::fs::remove_dir_all(&dir).expect("cleanup temp output");
}

#[test]
fn skips_output_files_when_scenario_declares_none() {
    let dir = std::env::temp_dir().join(format!("duan-no-output-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let scenario_path = dir.join("scenario.duan");

    Executor::new(Registry::new())
        .execute_recorded(
            &manifest(None),
            &scenario_path,
            &FactoryRegistry::new(),
            &ProjectionRegistry::new(),
        )
        .expect("plain execution");

    assert_eq!(std::fs::read_dir(&dir).expect("temp dir").count(), 0);
    std::fs::remove_dir_all(&dir).expect("cleanup temp dir");
}
