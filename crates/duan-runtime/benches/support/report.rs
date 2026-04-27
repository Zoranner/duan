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
}

impl ReportWriter {
    pub fn new(root: impl AsRef<Path>) -> Self {
        Self {
            root: root.as_ref().to_path_buf(),
        }
    }

    pub fn write(&self, title: &str, rows: &[BenchReportRow]) -> io::Result<()> {
        fs::create_dir_all(&self.root)?;
        fs::write(
            self.root.join("report.md"),
            self.render_markdown(title, rows),
        )?;
        let csv = self.render_csv(rows);
        fs::write(self.root.join("benchmark-results.csv"), &csv)?;
        if let Some(bench) = single_bench_name(rows) {
            fs::write(self.root.join(format!("{bench}.csv")), csv)?;
        }
        Ok(())
    }

    fn render_markdown(&self, title: &str, rows: &[BenchReportRow]) -> String {
        let mut out = String::new();
        out.push_str("# DUAN Internal Benchmark Report\n\n");
        out.push_str(title);
        out.push_str("\n\n");
        out.push_str(
            "| bench | workload | steps | entities | events | reactions | observers | spawns | destroys | domain computes | determinism hash |\n",
        );
        out.push_str(
            "| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |\n",
        );
        for row in rows {
            let obs = &row.observation;
            out.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
                row.bench,
                row.workload,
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

    fn render_csv(&self, rows: &[BenchReportRow]) -> String {
        let mut out =
            String::from("bench,workload,steps,entities,events,reactions,observers,spawns,destroys,domain_computes,determinism_hash\n");
        for row in rows {
            let obs = &row.observation;
            out.push_str(&format!(
                "{},{},{},{},{},{},{},{},{},{},{}\n",
                row.bench,
                row.workload,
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
}

fn single_bench_name(rows: &[BenchReportRow]) -> Option<&'static str> {
    let first = rows.first()?.bench;
    rows.iter().all(|row| row.bench == first).then_some(first)
}
