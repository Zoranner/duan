use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BenchObservation {
    pub steps: usize,
    pub entity_count: usize,
    pub events: u64,
    pub reactions: u64,
    pub observers: u64,
    pub spawns: u64,
    pub destroys: u64,
    pub domain_computes: u64,
    pub determinism_hash: u64,
}

#[derive(Clone, Debug)]
pub struct BenchReportRow {
    pub bench: &'static str,
    pub workload: &'static str,
    pub observation: BenchObservation,
}

pub struct ReportWriter {
    root: PathBuf,
    criterion_root: PathBuf,
}

#[derive(Clone, Debug)]
struct ReportRecord {
    bench: String,
    workload: String,
    observation: BenchObservation,
}

impl ReportWriter {
    pub fn new(root: impl AsRef<Path>) -> Self {
        let root = root.as_ref().to_path_buf();
        let criterion_root = root
            .parent()
            .map(|parent| parent.join("criterion"))
            .unwrap_or_else(|| PathBuf::from("target/criterion"));
        Self {
            root,
            criterion_root,
        }
    }

    pub fn with_criterion_root(mut self, criterion_root: impl AsRef<Path>) -> Self {
        self.criterion_root = criterion_root.as_ref().to_path_buf();
        self
    }

    pub fn write(&self, title: &str, rows: &[BenchReportRow]) -> io::Result<()> {
        fs::create_dir_all(&self.root)?;
        let mut records = self.read_existing_records()?;
        merge_rows(&mut records, rows);
        records.sort_by(|left, right| {
            left.bench
                .cmp(&right.bench)
                .then_with(|| left.workload.cmp(&right.workload))
        });

        let estimates = read_criterion_estimates(&self.criterion_root, &records)?;
        fs::write(
            self.root.join("report.md"),
            render_markdown(title, &records, &estimates),
        )?;
        fs::write(
            self.root.join("benchmark-results.csv"),
            render_csv(&records),
        )?;
        if !estimates.is_empty() {
            fs::write(
                self.root.join("criterion-results.csv"),
                render_criterion_csv(&estimates),
            )?;
        }

        for bench in rows.iter().map(|row| row.bench).collect::<Vec<_>>() {
            let bench_records: Vec<_> = records
                .iter()
                .filter(|record| record.bench == bench)
                .cloned()
                .collect();
            fs::write(
                self.root.join(format!("{bench}.csv")),
                render_csv(&bench_records),
            )?;
        }
        Ok(())
    }

    fn read_existing_records(&self) -> io::Result<Vec<ReportRecord>> {
        let path = self.root.join("benchmark-results.csv");
        if !path.exists() {
            return Ok(Vec::new());
        }
        let csv = fs::read_to_string(path)?;
        Ok(parse_csv_records(&csv))
    }
}

fn merge_rows(records: &mut Vec<ReportRecord>, rows: &[BenchReportRow]) {
    let incoming_benches: Vec<_> = rows.iter().map(|row| row.bench).collect();
    records.retain(|record| {
        !incoming_benches
            .iter()
            .any(|incoming| record.bench == *incoming)
    });
    for row in rows {
        records.push(ReportRecord {
            bench: row.bench.to_string(),
            workload: row.workload.to_string(),
            observation: row.observation.clone(),
        });
    }
}

#[derive(Clone, Debug)]
struct CriterionEstimate {
    criterion_id: String,
    mean_ns: f64,
    lower_ns: f64,
    upper_ns: f64,
}

fn render_markdown(
    title: &str,
    records: &[ReportRecord],
    estimates: &[CriterionEstimate],
) -> String {
    let mut out = String::new();
    out.push_str("# DUAN Internal Benchmark Report\n\n");
    out.push_str(title);
    out.push_str("\n\n");
    out.push_str("## Observations\n\n");
    out.push_str(
        "| bench | workload | steps | entities | events | reactions | observers | spawns | destroys | domain computes | determinism hash |\n",
    );
    out.push_str("| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |\n");
    for record in records {
        let obs = &record.observation;
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
            record.bench,
            record.workload,
            obs.steps,
            obs.entity_count,
            obs.events,
            obs.reactions,
            obs.observers,
            obs.spawns,
            obs.destroys,
            obs.domain_computes,
            obs.determinism_hash
        ));
    }
    if !estimates.is_empty() {
        out.push_str("\n## Criterion Timing Estimates\n\n");
        out.push_str("| criterion id | mean ns | lower ns | upper ns |\n");
        out.push_str("| --- | ---: | ---: | ---: |\n");
        for estimate in estimates {
            out.push_str(&format!(
                "| {} | {:.2} | {:.2} | {:.2} |\n",
                estimate.criterion_id, estimate.mean_ns, estimate.lower_ns, estimate.upper_ns
            ));
        }
    }
    out
}

fn render_csv(records: &[ReportRecord]) -> String {
    let mut out =
        String::from("bench,workload,steps,entities,events,reactions,observers,spawns,destroys,domain_computes,determinism_hash\n");
    for record in records {
        let obs = &record.observation;
        out.push_str(&format!(
            "{},{},{},{},{},{},{},{},{},{},{}\n",
            record.bench,
            record.workload,
            obs.steps,
            obs.entity_count,
            obs.events,
            obs.reactions,
            obs.observers,
            obs.spawns,
            obs.destroys,
            obs.domain_computes,
            obs.determinism_hash
        ));
    }
    out
}

fn parse_csv_records(csv: &str) -> Vec<ReportRecord> {
    csv.lines().skip(1).filter_map(parse_csv_record).collect()
}

fn parse_csv_record(line: &str) -> Option<ReportRecord> {
    let columns: Vec<_> = line.split(',').collect();
    if columns.len() != 11 {
        return None;
    }
    Some(ReportRecord {
        bench: columns[0].to_string(),
        workload: columns[1].to_string(),
        observation: BenchObservation {
            steps: columns[2].parse().ok()?,
            entity_count: columns[3].parse().ok()?,
            events: columns[4].parse().ok()?,
            reactions: columns[5].parse().ok()?,
            observers: columns[6].parse().ok()?,
            spawns: columns[7].parse().ok()?,
            destroys: columns[8].parse().ok()?,
            domain_computes: columns[9].parse().ok()?,
            determinism_hash: columns[10].parse().ok()?,
        },
    })
}

fn read_criterion_estimates(
    root: &Path,
    records: &[ReportRecord],
) -> io::Result<Vec<CriterionEstimate>> {
    if !root.exists() {
        return Ok(Vec::new());
    }
    let active_benches: Vec<_> = records.iter().map(|record| record.bench.as_str()).collect();
    let mut estimates = BTreeMap::<String, CriterionEstimate>::new();
    collect_criterion_estimates(root, root, &mut estimates)?;
    Ok(estimates
        .into_values()
        .filter(|estimate| {
            estimate
                .criterion_id
                .split('/')
                .next()
                .is_some_and(|bench| active_benches.contains(&bench))
        })
        .collect())
}

fn collect_criterion_estimates(
    root: &Path,
    current: &Path,
    estimates: &mut BTreeMap<String, CriterionEstimate>,
) -> io::Result<()> {
    for entry in fs::read_dir(current)? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            collect_criterion_estimates(root, &path, estimates)?;
        } else if entry.file_name() == "estimates.json" {
            if let Some(estimate) = parse_criterion_estimate(root, &path)? {
                estimates.insert(estimate.criterion_id.clone(), estimate);
            }
        }
    }
    Ok(())
}

fn parse_criterion_estimate(root: &Path, path: &Path) -> io::Result<Option<CriterionEstimate>> {
    let Some(parent) = path.parent() else {
        return Ok(None);
    };
    let Some(sample_kind) = parent.file_name().and_then(|name| name.to_str()) else {
        return Ok(None);
    };
    if sample_kind == "change" {
        return Ok(None);
    }
    if sample_kind != "new" && sample_kind != "base" {
        return Ok(None);
    }

    let id_path = parent.parent().unwrap_or(parent);
    let Ok(relative_id) = id_path.strip_prefix(root) else {
        return Ok(None);
    };
    let criterion_id = relative_id
        .components()
        .filter_map(|component| component.as_os_str().to_str())
        .collect::<Vec<_>>()
        .join("/");
    if criterion_id.is_empty() {
        return Ok(None);
    }

    let json = fs::read_to_string(path)?;
    let value: serde_json::Value = serde_json::from_str(&json).map_err(io::Error::other)?;
    let Some(mean) = value.get("mean") else {
        return Ok(None);
    };
    let Some(interval) = mean.get("confidence_interval") else {
        return Ok(None);
    };
    let Some(mean_ns) = mean.get("point_estimate").and_then(|value| value.as_f64()) else {
        return Ok(None);
    };
    let Some(lower_ns) = interval.get("lower_bound").and_then(|value| value.as_f64()) else {
        return Ok(None);
    };
    let Some(upper_ns) = interval.get("upper_bound").and_then(|value| value.as_f64()) else {
        return Ok(None);
    };

    Ok(Some(CriterionEstimate {
        criterion_id,
        mean_ns,
        lower_ns,
        upper_ns,
    }))
}

fn render_criterion_csv(estimates: &[CriterionEstimate]) -> String {
    let mut out = String::from("criterion_id,mean_ns,lower_ns,upper_ns\n");
    for estimate in estimates {
        out.push_str(&format!(
            "{},{:.2},{:.2},{:.2}\n",
            estimate.criterion_id, estimate.mean_ns, estimate.lower_ns, estimate.upper_ns
        ));
    }
    out
}
