//! 场景输出写入
//!
//! 帧和事件写 JSONL，指标写 JSON；先写临时文件再重命名。

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Component, Path, PathBuf};

use serde::Serialize;

use crate::execution::observer::{
    EventRecord, FrameRecord, RunMetrics, RunObserver, FORMAT_VERSION,
};
use crate::execution::{ExecError, ExecResult, ExecutionReport};
use crate::scenario::Manifest;

/// 解析场景声明的输出路径
///
/// 相对路径按场景文件目录解析；拒绝绝对路径和 `..` 逃逸。
pub fn resolve_output_path(scenario_path: &Path, declared: &str) -> ExecResult<PathBuf> {
    let declared_path = Path::new(declared);
    if declared_path.is_absolute() {
        return Err(ExecError::InvalidOutputPath {
            path: declared.to_owned(),
            detail: "absolute paths are not portable".to_owned(),
        });
    }
    if declared_path
        .components()
        .any(|component| matches!(component, Component::ParentDir))
    {
        return Err(ExecError::InvalidOutputPath {
            path: declared.to_owned(),
            detail: "parent directory segments are not allowed".to_owned(),
        });
    }

    let base = scenario_path.parent().unwrap_or_else(|| Path::new("."));
    Ok(base.join(declared_path))
}

/// 输出会话
pub struct OutputSession {
    frames: Option<JsonlWriter>,
    events: Option<JsonlWriter>,
    metrics: Option<PathBuf>,
    event_counts: BTreeMap<String, u64>,
}

impl OutputSession {
    /// 按场景声明创建输出会话；没有 `outputs` 时返回 `None`
    pub fn from_manifest(manifest: &Manifest, scenario_path: &Path) -> ExecResult<Option<Self>> {
        let Some(outputs) = manifest.outputs.as_ref() else {
            return Ok(None);
        };

        let mut session = Self {
            frames: None,
            events: None,
            metrics: None,
            event_counts: BTreeMap::new(),
        };
        for (name, declared) in outputs.paths() {
            let path = resolve_output_path(scenario_path, declared)?;
            match name {
                "frames" => session.frames = Some(JsonlWriter::create(&path)?),
                "events" => session.events = Some(JsonlWriter::create(&path)?),
                "metrics" => session.metrics = Some(path),
                _ => {}
            }
        }
        Ok(Some(session))
    }

    fn write_metrics(&self, report: &ExecutionReport) -> ExecResult<()> {
        let Some(path) = self.metrics.as_ref() else {
            return Ok(());
        };
        let metrics = RunMetrics {
            format_version: FORMAT_VERSION,
            scenario_id: report.scenario_id.clone(),
            executed_steps: report.executed_steps,
            simulated_time: report.simulated_time,
            entity_count: report.entities_alive,
            event_counts: self.event_counts.clone(),
        };
        write_json_atomic(path, &metrics)
    }
}

impl RunObserver for OutputSession {
    fn on_frame(&mut self, frame: &FrameRecord) -> ExecResult<()> {
        if let Some(writer) = self.frames.as_mut() {
            writer.write_record(frame)?;
        }
        Ok(())
    }

    fn on_event(&mut self, event: &EventRecord) -> ExecResult<()> {
        *self.event_counts.entry(event.event_id.clone()).or_insert(0) += 1;
        if let Some(writer) = self.events.as_mut() {
            writer.write_record(event)?;
        }
        Ok(())
    }

    fn on_finish(&mut self, report: &ExecutionReport) -> ExecResult<()> {
        if let Some(writer) = self.frames.take() {
            writer.finish()?;
        }
        if let Some(writer) = self.events.take() {
            writer.finish()?;
        }
        self.write_metrics(report)
    }
}

struct JsonlWriter {
    path: PathBuf,
    temp: PathBuf,
    file: BufWriter<File>,
}

impl JsonlWriter {
    fn create(path: &Path) -> ExecResult<Self> {
        let temp = temp_path(path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|source| ExecError::OutputIo {
                path: path.to_path_buf(),
                source,
            })?;
        }
        let file = File::create(&temp).map_err(|source| ExecError::OutputIo {
            path: path.to_path_buf(),
            source,
        })?;
        Ok(Self {
            path: path.to_path_buf(),
            temp,
            file: BufWriter::new(file),
        })
    }

    fn write_record(&mut self, record: &impl Serialize) -> ExecResult<()> {
        serde_json::to_writer(&mut self.file, record)?;
        self.file
            .write_all(b"\n")
            .map_err(|source| ExecError::OutputIo {
                path: self.path.clone(),
                source,
            })
    }

    fn finish(mut self) -> ExecResult<()> {
        self.file.flush().map_err(|source| ExecError::OutputIo {
            path: self.path.clone(),
            source,
        })?;
        fs::rename(&self.temp, &self.path).map_err(|source| ExecError::OutputIo {
            path: self.path.clone(),
            source,
        })
    }
}

fn write_json_atomic(path: &Path, value: &impl Serialize) -> ExecResult<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|source| ExecError::OutputIo {
            path: path.to_path_buf(),
            source,
        })?;
    }
    let temp = temp_path(path);
    let file = File::create(&temp).map_err(|source| ExecError::OutputIo {
        path: path.to_path_buf(),
        source,
    })?;
    let mut writer = BufWriter::new(file);
    serde_json::to_writer_pretty(&mut writer, value)?;
    writer
        .write_all(b"\n")
        .map_err(|source| ExecError::OutputIo {
            path: path.to_path_buf(),
            source,
        })?;
    writer.flush().map_err(|source| ExecError::OutputIo {
        path: path.to_path_buf(),
        source,
    })?;
    fs::rename(&temp, path).map_err(|source| ExecError::OutputIo {
        path: path.to_path_buf(),
        source,
    })
}

fn temp_path(path: &Path) -> PathBuf {
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "output".to_owned());
    path.with_file_name(format!("{file_name}.tmp"))
}
