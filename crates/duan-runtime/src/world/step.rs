//! 7 阶段仿真循环
//!
//! ```text
//! Phase 1  clock.tick(delta_time)        时间推进
//! Phase 2  冻结 Snapshot                 实体 tick（每实体调用 Entity::tick）
//! Phase 3  冻结 Snapshot                 域计算（按调度顺序）
//! Phase 4  timer -> command            定时器桥接
//! Phase 5  事件分发                      按类型分发到 Reaction / Observer
//! Phase 6  command commit              批量执行 spawn/destroy
//! Phase 7  cleanup                      清理已销毁实体
//! ```

use crate::diagnostics::{FramePhase, LogLevel};
use crate::domain::ComputeResources;
use crate::entity::context::EntityContext;
use crate::entity::id::EntityId;
use crate::event::BufferedEvent;
use crate::snapshot::Snapshot;
use std::sync::Arc;

use super::World;

/// 执行一步仿真
pub(crate) fn run(world: &mut World, delta_time: f64) {
    // Phase 1：时间推进
    let frame_delta_time = world.clock.tick(delta_time);
    if frame_delta_time == 0.0 {
        return;
    }
    world.in_step = true;
    world.clock.current_delta_time = frame_delta_time;

    let time = world.clock.time;
    let step_count = world.clock.step_count;

    if world.logger().enabled(LogLevel::Debug) {
        let message =
            format!("step #{step_count} begin  time={time:.6}  delta_time={frame_delta_time:.6}");
        world.emit_at(
            LogLevel::Debug,
            FramePhase::StepStart,
            frame_delta_time,
            None,
            "duan::step",
            &message,
        );
    }

    // Phase 2：冻结快照 + Entity tick
    let s0 = Snapshot::from_frozen(Arc::clone(&world.stable_snapshot));
    do_entity_ticks(world, &s0, frame_delta_time);

    // Phase 3：域计算
    let dirty = world.storage.dirty_visible_types().clone();
    let s1 = Snapshot::from_frozen(
        world
            .storage
            .freeze_visible_overlay(&world.stable_snapshot, &dirty),
    );
    do_domain_compute(world, &s1, frame_delta_time);

    // 定时器检查（在域计算后、事件分发前）
    world.handle_timer_events();

    // Phase 4：事件分发
    let events = world.events.drain();
    if !events.is_empty() && world.logger().enabled(LogLevel::Debug) {
        let message = format!("dispatching {} event(s)", events.len());
        world.emit_at(
            LogLevel::Debug,
            FramePhase::EventDispatch,
            frame_delta_time,
            None,
            "duan::step",
            &message,
        );
    }
    do_event_dispatch(world, events, frame_delta_time);

    // Phase 6：命令提交
    world.commit_commands();

    // Phase 7：生命周期管理
    world.cleanup_destroyed();
    world.refresh_stable_snapshot();
    world.in_step = false;

    if world.logger().enabled(LogLevel::Debug) {
        let message = format!("step #{step_count} end");
        world.emit_at(
            LogLevel::Debug,
            FramePhase::StepEnd,
            frame_delta_time,
            None,
            "duan::step",
            &message,
        );
    }
}

// ──── Phase 2：Entity tick ────────────────────────────────────────────────

fn do_entity_ticks(world: &mut World, snapshot: &Snapshot, delta_time: f64) {
    type TickEntry = (EntityId, fn(&mut EntityContext));
    let mut active: Vec<TickEntry> = world
        .entities
        .values()
        .filter(|r| r.lifecycle.is_active())
        .map(|r| (r.id, r.tick_fn))
        .collect();
    active.sort_unstable_by_key(|(id, _)| *id);

    let entity_count = active.len();
    if world.logger().enabled(LogLevel::Trace) {
        let message = format!("entity tick phase: {entity_count} active entities");
        world.emit_at(
            LogLevel::Trace,
            FramePhase::EntityTick,
            delta_time,
            None,
            "duan::step",
            &message,
        );
    }

    for (id, tick_fn) in active {
        if world.logger().enabled(LogLevel::Trace) {
            world.emit_at(
                LogLevel::Trace,
                FramePhase::EntityTick,
                delta_time,
                Some(id),
                "duan::entity",
                &format!("tick {id}"),
            );
        }

        let mut ctx = EntityContext {
            entity_id: id,
            storage: &mut world.storage,
            snapshot,
            commands: &mut world.command_buffer,
            events: &mut world.events,
            clock: &world.clock,
            logger: &world.logger,
            delta_time,
        };
        tick_fn(&mut ctx);
    }
}

// ──── Phase 3：Domain compute ─────────────────────────────────────────────

fn do_domain_compute(world: &mut World, snapshot: &Snapshot, delta_time: f64) {
    let order = world.scheduler.execution_order.clone();

    let domain_count = order.len();
    if world.logger().enabled(LogLevel::Trace) {
        let message = format!("domain compute phase: {domain_count} domain(s)");
        world.emit_at(
            LogLevel::Trace,
            FramePhase::DomainCompute,
            delta_time,
            None,
            "duan::step",
            &message,
        );
    }

    let mut domains = std::mem::take(&mut world.domains);

    for (pos, idx) in order.iter().enumerate() {
        if world.logger().enabled(LogLevel::Trace) {
            world.emit_at(
                LogLevel::Trace,
                FramePhase::DomainCompute,
                delta_time,
                None,
                "duan::domain",
                &format!("compute domain[{pos}] idx={idx}"),
            );
        }

        domains[*idx].compute_dyn(ComputeResources {
            storage: &mut world.storage,
            snapshot,
            commands: &mut world.command_buffer,
            events: &mut world.events,
            clock: &world.clock,
            logger: &world.logger,
            delta_time,
        });
    }

    world.domains = domains;
}

// ──── Phase 4：事件分发 ───────────────────────────────────────────────────

/// 将本帧事件按类型分发到反应器与观察器。
///
/// 分发顺序：先依次执行所有反应器，再依次执行所有观察器。
/// 同一事件类型的多个处理器按注册顺序调用。
fn do_event_dispatch(world: &mut World, events: Vec<BufferedEvent>, frame_delta_time: f64) {
    for buffered_event in events {
        if world.logger().enabled(LogLevel::Trace) {
            world.emit_at(
                LogLevel::Trace,
                FramePhase::EventDispatch,
                frame_delta_time,
                None,
                "duan::step",
                &format!("dispatch event '{}'", buffered_event.name),
            );
        }

        // 先执行反应器。生命周期改动会延迟到统一 command commit point。
        // 将 reactions 暂时移出以满足借用检查器，执行后归还
        if let Some(mut reactions) = world.reactions.remove(&buffered_event.type_id) {
            for r in &mut reactions {
                r.react_dyn(buffered_event.inner.as_ref(), world);
            }
            world.reactions.insert(buffered_event.type_id, reactions);
        }

        // 再执行观察器（只读消费）
        if let Some(mut observers) = world.observers.remove(&buffered_event.type_id) {
            for o in &mut observers {
                o.observe_dyn(buffered_event.inner.as_ref(), world);
            }
            world.observers.insert(buffered_event.type_id, observers);
        }
    }
}
