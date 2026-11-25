//! 执行观察端口
//!
//! 执行循环只负责推进世界并把结果交给观察者，文件写入留在输出模块。

use std::collections::BTreeMap;

use serde::Serialize;

use crate::execution::{ExecResult, ExecutionReport};
use crate::scenario::{Manifest, Value};

/// 输出格式版本
pub const FORMAT_VERSION: u32 = 1;

/// 单帧投影
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FrameRecord {
    pub format_version: u32,
    pub time: f64,
    pub step: u64,
    pub entities: Vec<EntityFrame>,
}

/// 单帧内的实体投影
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EntityFrame {
    pub id: String,
    pub type_id: Option<String>,
    pub components: BTreeMap<String, Value>,
}

/// 单条事件投影
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct EventRecord {
    pub format_version: u32,
    pub time: f64,
    pub step: u64,
    pub event_id: String,
    pub payload: Value,
}

/// 运行指标
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct RunMetrics {
    pub format_version: u32,
    pub scenario_id: String,
    pub executed_steps: u64,
    pub simulated_time: f64,
    pub entity_count: usize,
    pub event_counts: BTreeMap<String, u64>,
}

/// 执行观察者
///
/// 默认实现为空操作；输出模块实现该 trait 负责落盘。
pub trait RunObserver {
    fn on_start(&mut self, _manifest: &Manifest) -> ExecResult<()> {
        Ok(())
    }

    fn on_frame(&mut self, _frame: &FrameRecord) -> ExecResult<()> {
        Ok(())
    }

    fn on_event(&mut self, _event: &EventRecord) -> ExecResult<()> {
        Ok(())
    }

    fn on_finish(&mut self, _report: &ExecutionReport) -> ExecResult<()> {
        Ok(())
    }
}
