//! 调度器
//!
//! 在 `World::build()` 时静态分析所有域的依赖关系，构建有序执行计划。
//!
//! # 分析内容
//!
//! 1. **写入冲突检测**：两个域声明写入同一 Reality 类型
//! 2. **循环依赖检测**：`After` 形成环
//! 3. **拓扑排序**：按 `After` 依赖关系生成执行顺序（Kahn 算法）
//!
//! # 执行计划
//!
//! 返回 `Vec<usize>`，每个元素是域在注册列表中的索引，按计算顺序排列。
//! 同层（无依赖关系）的域可并行执行（后续扩展），当前为顺序执行。

use std::any::TypeId;
use std::collections::{HashMap, HashSet};
use std::fmt;

/// 域调度信息（框架内部使用）
pub(crate) struct DomainInfo {
    pub type_id: TypeId,
    pub writes: Vec<TypeId>,
    pub after: Vec<TypeId>,
}

/// 世界构建失败原因。
///
/// `WorldBuilder::try_build()` 返回此类型，供 Editor、CLI、generated runner 等宿主
/// 匹配具体错误种类；`WorldBuilder::build()` 会继续把它转换成 panic，保留手写 Rust 的
/// 快速失败体验。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorldBuildError {
    /// 多个域声明写入同一个 Reality 类型。
    WriteConflict {
        component_type: TypeId,
        writer_index: usize,
        previous_writer_index: usize,
    },
    /// 已注册域的 `After` 依赖形成循环，无法完成拓扑排序。
    DependencyCycle {
        domain_count: usize,
        sorted_count: usize,
    },
}

impl fmt::Display for WorldBuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WriteConflict {
                component_type,
                writer_index,
                previous_writer_index,
            } => write!(
                f,
                "写入冲突：域 #{writer_index} 和域 #{previous_writer_index} 同时声明写入组件 {component_type:?}。每个 Reality 类型只能由唯一的域写入。"
            ),
            Self::DependencyCycle {
                domain_count,
                sorted_count,
            } => write!(
                f,
                "域依赖存在循环：共 {domain_count} 个域，但只能排序 {sorted_count} 个。请检查 Domain::After 中是否存在环形依赖。"
            ),
        }
    }
}

impl std::error::Error for WorldBuildError {}

/// 调度器
///
/// 持有域执行顺序（索引列表），在 `World::build()` 时构建一次，运行期不变。
pub(crate) struct Scheduler {
    /// 按执行顺序排列的域索引（对应 World 的 domains 列表）
    pub(crate) execution_order: Vec<usize>,
}

impl Scheduler {
    /// 构建调度器，失败时返回结构化错误。
    ///
    /// - `infos`：各域的调度信息（顺序与 World.domains 一致）
    pub(crate) fn try_build(infos: &[DomainInfo]) -> Result<Self, WorldBuildError> {
        // 1. 检测写入冲突
        let mut write_owners: HashMap<TypeId, usize> = HashMap::new();
        for (idx, info) in infos.iter().enumerate() {
            for &type_id in &info.writes {
                if let Some(&prev_idx) = write_owners.get(&type_id) {
                    return Err(WorldBuildError::WriteConflict {
                        component_type: type_id,
                        writer_index: idx,
                        previous_writer_index: prev_idx,
                    });
                }
                write_owners.insert(type_id, idx);
            }
        }

        // 2. 建立 TypeId → index 映射
        let type_to_idx: HashMap<TypeId, usize> = infos
            .iter()
            .enumerate()
            .map(|(idx, info)| (info.type_id, idx))
            .collect();

        // 3. 构建邻接表（after[i] = {j} 表示 j 必须在 i 之前执行）
        let n = infos.len();
        let mut in_degree = vec![0usize; n];
        let mut deps: Vec<HashSet<usize>> = vec![HashSet::new(); n]; // deps[i] = i 依赖的集合

        for (idx, info) in infos.iter().enumerate() {
            for &dep_tid in &info.after {
                if let Some(&dep_idx) = type_to_idx.get(&dep_tid) {
                    if deps[idx].insert(dep_idx) {
                        in_degree[idx] += 1;
                    }
                }
                // 若依赖的域未注册，忽略（允许可选依赖）
            }
        }

        // 4. Kahn 拓扑排序
        let mut queue: Vec<usize> = (0..n).filter(|&i| in_degree[i] == 0).collect();
        // 固定顺序保证可复现性
        queue.sort_unstable();

        // 构建反向图：before[j] = j 完成后需降低 in_degree 的节点集合
        let mut successors: Vec<Vec<usize>> = vec![Vec::new(); n];
        for (idx, dep_set) in deps.iter().enumerate() {
            for &dep in dep_set {
                successors[dep].push(idx);
            }
        }

        let mut order = Vec::with_capacity(n);
        while !queue.is_empty() {
            // 取 in_degree 为 0 的最小 index（保证同层稳定排序）
            queue.sort_unstable();
            let cur = queue.remove(0);
            order.push(cur);

            for &succ in &successors[cur] {
                in_degree[succ] -= 1;
                if in_degree[succ] == 0 {
                    queue.push(succ);
                }
            }
        }

        if order.len() != n {
            return Err(WorldBuildError::DependencyCycle {
                domain_count: n,
                sorted_count: order.len(),
            });
        }

        Ok(Self {
            execution_order: order,
        })
    }

    /// 构建调度器。
    ///
    /// # Panics
    ///
    /// - 两个域声明写入同一 Reality 类型
    /// - `After` 依赖形成循环
    pub(crate) fn build(infos: &[DomainInfo]) -> Self {
        Self::try_build(infos).unwrap_or_else(|err| panic!("{err}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_info(type_id: TypeId, writes: Vec<TypeId>, after: Vec<TypeId>) -> DomainInfo {
        DomainInfo {
            type_id,
            writes,
            after,
        }
    }

    struct DomainA;
    struct DomainB;

    #[test]
    fn test_scheduler_no_deps() {
        let infos = vec![
            make_info(TypeId::of::<DomainA>(), vec![], vec![]),
            make_info(TypeId::of::<DomainB>(), vec![], vec![]),
        ];
        let sched = Scheduler::build(&infos);
        assert_eq!(sched.execution_order.len(), 2);
    }

    #[test]
    fn test_scheduler_ordered() {
        // B must run after A
        let infos = vec![
            make_info(TypeId::of::<DomainA>(), vec![], vec![]),
            make_info(
                TypeId::of::<DomainB>(),
                vec![],
                vec![TypeId::of::<DomainA>()],
            ),
        ];
        let sched = Scheduler::build(&infos);
        let a_pos = sched.execution_order.iter().position(|&i| i == 0).unwrap();
        let b_pos = sched.execution_order.iter().position(|&i| i == 1).unwrap();
        assert!(a_pos < b_pos);
    }

    #[test]
    #[should_panic(expected = "循环")]
    fn test_scheduler_cycle() {
        // A after B, B after A → cycle
        let infos = vec![
            make_info(
                TypeId::of::<DomainA>(),
                vec![],
                vec![TypeId::of::<DomainB>()],
            ),
            make_info(
                TypeId::of::<DomainB>(),
                vec![],
                vec![TypeId::of::<DomainA>()],
            ),
        ];
        Scheduler::build(&infos);
    }

    #[test]
    #[should_panic(expected = "写入冲突")]
    fn test_scheduler_write_conflict() {
        struct RealityX;
        let tid = TypeId::of::<RealityX>();
        let infos = vec![
            make_info(TypeId::of::<DomainA>(), vec![tid], vec![]),
            make_info(TypeId::of::<DomainB>(), vec![tid], vec![]),
        ];
        Scheduler::build(&infos);
    }
}
