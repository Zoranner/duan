//! 世界（World）
//!
//! 仿真系统的顶层容器，协调实体、域、时钟和事件的工作。

pub(crate) mod builder;
pub(crate) mod step;

pub use crate::engine::scheduler::WorldBuildError;
pub use builder::WorldBuilder;

use std::any::TypeId;
use std::collections::HashMap;
use std::sync::Arc;

use crate::diagnostics::{FramePhase, LogContext, LogLevel, LoggerHandle};
use crate::domain::AnyDomain;
use crate::engine::commands::{CommandBuffer, WorldCommand};
use crate::engine::scheduler::Scheduler;
use crate::engine::timers::{TimeClock, Timer, TimerCallback, TimerManager};
use crate::entity::id::{EntityAllocator, EntityId};
use crate::entity::{
    dispatch_tick, ComponentBundle, Entity, EntityRecord, Lifecycle, PendingSpawn,
};
use crate::event::{AnyObserver, AnyReaction, EventBuffer};
use crate::storage::{FrozenStorage, Storage};

// ──── World ───────────────────────────────────────────────────────────────

/// 仿真世界
///
/// 顶层容器，驱动执行契约定义的仿真循环。通过 [`World::builder()`] 构建。
pub struct World {
    pub(crate) clock: TimeClock,
    pub(crate) storage: Storage,
    pub(crate) stable_snapshot: Arc<FrozenStorage>,
    pub(crate) entities: HashMap<EntityId, EntityRecord>,
    pub(crate) allocator: EntityAllocator,
    pub(crate) domains: Vec<Box<dyn AnyDomain>>,
    pub(crate) scheduler: Scheduler,
    pub(crate) events: EventBuffer,
    pub(crate) command_buffer: CommandBuffer,
    pub(crate) timer_manager: TimerManager,
    pub(crate) reactions: HashMap<TypeId, Vec<Box<dyn AnyReaction>>>,
    pub(crate) observers: HashMap<TypeId, Vec<Box<dyn AnyObserver>>>,
    pub(crate) logger: LoggerHandle,
    pub(crate) in_step: bool,
}

impl World {
    pub fn new() -> Self {
        WorldBuilder::new().build()
    }

    pub fn builder() -> WorldBuilder {
        WorldBuilder::new()
    }

    // ──── Spawn / Destroy ────────────────────────────────────────────────

    /// 生成实体
    ///
    /// 在帧外调用时立即落地；在 step 内调用时会预留 EntityId 并延迟到 command commit point 生效。
    pub fn spawn<E: Entity>(&mut self) -> EntityId {
        self.spawn_with_pending(PendingSpawn::new::<E>(E::bundle()))
    }

    /// 生成实体并附加额外组件（覆盖 bundle 中的同类组件）
    pub fn spawn_with<E: Entity>(
        &mut self,
        extra: impl ComponentBundle + Send + 'static,
    ) -> EntityId {
        self.spawn_with_pending(PendingSpawn {
            apply_fn: Box::new(move |id, storage| {
                E::bundle().apply(id, storage);
                extra.apply(id, storage);
            }),
            tick_fn: dispatch_tick::<E>,
            type_id: E::type_id(),
        })
    }

    /// 生成实体，通过闭包构造额外组件（支持依赖 EntityId 的初始化）
    ///
    /// 与 [`spawn_with`](World::spawn_with) 的区别：闭包在分配 EntityId 后调用，
    /// 可在组件构造时使用 `id`（如 `id.local_index()`）。
    ///
    /// 主要用于 Reaction 中需要将 EntityId 编码进组件的场景。
    pub fn spawn_with_fn<E: Entity, B: ComponentBundle, F>(&mut self, f: F) -> EntityId
    where
        F: FnOnce(EntityId) -> B + Send + 'static,
    {
        self.spawn_with_pending(PendingSpawn {
            apply_fn: Box::new(move |id, storage| {
                E::bundle().apply(id, storage);
                f(id).apply(id, storage);
            }),
            tick_fn: dispatch_tick::<E>,
            type_id: E::type_id(),
        })
    }

    /// 销毁实体。
    ///
    /// 在帧外调用时立即执行；在 step 内调用时会延迟到统一 command commit point。
    pub fn destroy(&mut self, id: EntityId) {
        if self.in_step {
            self.command_buffer.push(WorldCommand::Destroy(id));
            return;
        }
        self.destroy_immediate(id);
        self.refresh_stable_snapshot();
    }

    /// 销毁实体（带过渡期，过渡期结束后移除）
    pub fn destroy_with_delay(&mut self, id: EntityId, delay: f64) {
        if let Some(rec) = self.entities.get_mut(&id) {
            if rec.lifecycle != Lifecycle::Active {
                return;
            }
            rec.lifecycle = Lifecycle::Destroying;
        } else {
            return;
        }
        self.timer_manager.remove_entity(id);
        self.timer_manager
            .schedule(id, Timer::self_destruct(self.clock.time + delay));
    }

    // ──── 查询 ──────────────────────────────────────────────────────────

    /// 读取实体的组件（只读）
    ///
    /// 主要用于宿主层（游戏循环、UI 展示、测试断言）读取实体组件（含事实等）。
    /// 域和实体的业务逻辑应优先使用各自的 Context API。
    pub fn get<T: crate::Component>(&self, id: EntityId) -> Option<&T> {
        self.storage.get::<T>(id)
    }

    /// 宿主侧检查实体组件（可变）
    ///
    /// 仅用于调试、测试和外部工具场景。
    /// 业务逻辑必须通过域（[`crate::DomainContext`]）或实体（[`crate::EntityContext`]）上下文修改世界；此处仅用于调试与外部工具。
    pub fn inspect_mut<T: crate::Component>(&mut self, id: EntityId) -> Option<&mut T> {
        self.storage.get_mut::<T>(id)
    }

    /// 遍历所有持有组件 T 的实体 ID
    ///
    /// 读取当前帧活跃存储（非快照）。
    /// 主要用于 Reaction 中查找特定组件的实体（如单例）；
    /// 域逻辑应使用 [`crate::DomainContext::entities`]。
    pub fn iter_entities<T: crate::Component>(&self) -> impl Iterator<Item = EntityId> + '_ {
        self.storage.iter::<T>().map(|(id, _)| id)
    }

    /// 检查实体是否存活
    pub fn is_alive(&self, id: EntityId) -> bool {
        self.entities
            .get(&id)
            .is_some_and(|r| r.lifecycle.is_alive())
    }

    /// 获取当前仿真时间（秒）
    pub fn time(&self) -> f64 {
        self.clock.time
    }

    /// 获取活跃实体数量
    pub fn entity_count(&self) -> usize {
        self.entities
            .values()
            .filter(|r| r.lifecycle.is_active())
            .count()
    }

    /// 按 EntityId 升序返回当前存活实体
    ///
    /// 遍历顺序固定，宿主侧输出和测试可以依赖该顺序。
    pub fn entity_ids(&self) -> impl Iterator<Item = EntityId> + '_ {
        let mut ids: Vec<_> = self
            .entities
            .iter()
            .filter(|(_, record)| record.lifecycle.is_alive())
            .map(|(id, _)| *id)
            .collect();
        ids.sort_unstable();
        ids.into_iter()
    }

    /// 读取实体类型标识
    ///
    /// 已销毁实体返回 `None`。普通实体返回 Rust 类型全名，
    /// 使用 `#[entity(id = "...")]` 的实体返回声明的条目 id。
    pub fn entity_type(&self, id: EntityId) -> Option<&'static str> {
        self.entities
            .get(&id)
            .filter(|record| record.lifecycle.is_alive())
            .map(|record| record.type_id)
    }

    /// 获取日志句柄
    pub fn logger(&self) -> &LoggerHandle {
        &self.logger
    }

    /// 以指定上下文写日志（框架与业务统一入口）
    #[inline]
    pub fn emit_at(
        &self,
        level: LogLevel,
        phase: FramePhase,
        delta_time: f64,
        entity_id: Option<EntityId>,
        target: &str,
        message: &str,
    ) {
        self.logger.emit(
            level,
            LogContext::new(
                phase,
                self.clock.time,
                delta_time,
                self.clock.step_count,
                entity_id,
            ),
            target,
            message,
        );
    }

    /// 记录 Trace 级别日志（无特定阶段，`FramePhase::None`）
    #[inline]
    pub fn trace(&self, target: &str, message: &str) {
        self.emit_at(
            LogLevel::Trace,
            FramePhase::None,
            0.0,
            None,
            target,
            message,
        );
    }

    /// 记录 Debug 级别日志（无特定阶段，`FramePhase::None`）
    #[inline]
    pub fn debug(&self, target: &str, message: &str) {
        self.emit_at(
            LogLevel::Debug,
            FramePhase::None,
            0.0,
            None,
            target,
            message,
        );
    }

    /// 记录 Info 级别日志（无特定阶段，`FramePhase::None`）
    #[inline]
    pub fn info(&self, target: &str, message: &str) {
        self.emit_at(LogLevel::Info, FramePhase::None, 0.0, None, target, message);
    }

    /// 记录 Warn 级别日志（无特定阶段，`FramePhase::None`）
    #[inline]
    pub fn warn(&self, target: &str, message: &str) {
        self.emit_at(LogLevel::Warn, FramePhase::None, 0.0, None, target, message);
    }

    /// 记录 Error 级别日志（无特定阶段，`FramePhase::None`）
    #[inline]
    pub fn error(&self, target: &str, message: &str) {
        self.emit_at(
            LogLevel::Error,
            FramePhase::None,
            0.0,
            None,
            target,
            message,
        );
    }

    /// 记录 EventDispatch 阶段的 Trace 日志
    #[inline]
    pub fn event_trace(&self, target: &str, message: &str) {
        self.emit_at(
            LogLevel::Trace,
            FramePhase::EventDispatch,
            self.clock.current_delta_time,
            None,
            target,
            message,
        );
    }

    /// 记录 EventDispatch 阶段的 Debug 日志
    #[inline]
    pub fn event_debug(&self, target: &str, message: &str) {
        self.emit_at(
            LogLevel::Debug,
            FramePhase::EventDispatch,
            self.clock.current_delta_time,
            None,
            target,
            message,
        );
    }

    /// 记录 EventDispatch 阶段的 Info 日志
    #[inline]
    pub fn event_info(&self, target: &str, message: &str) {
        self.emit_at(
            LogLevel::Info,
            FramePhase::EventDispatch,
            self.clock.current_delta_time,
            None,
            target,
            message,
        );
    }

    /// 记录 EventDispatch 阶段并绑定实体的 Info 日志
    #[inline]
    pub fn event_info_for(&self, entity_id: EntityId, target: &str, message: &str) {
        self.emit_at(
            LogLevel::Info,
            FramePhase::EventDispatch,
            self.clock.current_delta_time,
            Some(entity_id),
            target,
            message,
        );
    }

    /// 记录 EventDispatch 阶段并绑定实体的 Debug 日志
    #[inline]
    pub fn event_debug_for(&self, entity_id: EntityId, target: &str, message: &str) {
        self.emit_at(
            LogLevel::Debug,
            FramePhase::EventDispatch,
            self.clock.current_delta_time,
            Some(entity_id),
            target,
            message,
        );
    }

    // ──── 仿真控制 ───────────────────────────────────────────────────────

    /// 执行一步仿真
    ///
    /// 运行完整的执行契约循环，在事件分发阶段调用所有已注册的
    /// 反应器（[`crate::Reaction`]）和观察器（[`crate::Observer`]），
    /// 并在后续 command commit point 统一落地生命周期副作用。
    pub fn step(&mut self, delta_time: f64) {
        step::run(self, delta_time);
    }

    /// 暂停仿真
    pub fn pause(&mut self) {
        self.clock.pause();
    }

    /// 恢复仿真
    pub fn resume(&mut self) {
        self.clock.resume();
    }

    /// 设置时间比例
    pub fn set_time_scale(&mut self, scale: f64) {
        self.clock.set_time_scale(scale);
    }

    pub fn is_paused(&self) -> bool {
        self.clock.is_paused()
    }

    // ──── 定时器 ─────────────────────────────────────────────────────────

    /// 为实体调度定时器
    pub fn schedule_timer(&mut self, entity_id: EntityId, timer: Timer) {
        self.timer_manager.schedule(entity_id, timer);
    }

    /// 取消实体的定时器
    pub fn cancel_timer(&mut self, entity_id: EntityId, timer_id: &str) {
        self.timer_manager.cancel(entity_id, timer_id);
    }

    pub(crate) fn commit_commands(&mut self) {
        let commands = self.command_buffer.drain();
        let mut spawn_count = 0;
        let mut destroy_ids = Vec::new();

        for command in commands {
            match command {
                WorldCommand::Spawn { id, pending } => {
                    spawn_count += 1;
                    let spawn_id = if id.raw() == 0 {
                        self.allocator.allocate()
                    } else {
                        id
                    };
                    self.spawn_pending_immediate(spawn_id, pending);
                }
                WorldCommand::Destroy(id) => {
                    destroy_ids.push(id);
                }
            }
        }

        let destroy_count = self.destroy_many_immediate(&destroy_ids);

        if (spawn_count > 0 || destroy_count > 0) && self.logger().enabled(LogLevel::Debug) {
            let message =
                format!("commit_commands: spawned={spawn_count} destroyed={destroy_count}");
            self.emit_at(
                LogLevel::Debug,
                FramePhase::StepEnd,
                0.0,
                None,
                "duan::lifecycle",
                &message,
            );
        }
    }

    pub(crate) fn cleanup_destroyed(&mut self) {
        let destroyed: Vec<EntityId> = self
            .entities
            .iter()
            .filter(|(_, r)| r.lifecycle == Lifecycle::Destroyed)
            .map(|(id, _)| *id)
            .collect();
        let count = destroyed.len();
        for id in destroyed {
            self.entities.remove(&id);
            self.allocator.deallocate(id);
        }
        if count > 0 && self.logger().enabled(LogLevel::Debug) {
            let message = format!("cleanup_destroyed: removed={count}");
            self.emit_at(
                LogLevel::Debug,
                FramePhase::StepEnd,
                0.0,
                None,
                "duan::lifecycle",
                &message,
            );
        }
    }

    pub(crate) fn handle_timer_events(&mut self) {
        let time = self.clock.time;
        let fired = self.timer_manager.check(time);

        let fired_count = fired.len();
        if fired_count > 0 && self.logger().enabled(LogLevel::Debug) {
            let message = format!("timer fired: count={fired_count}");
            self.emit_at(
                LogLevel::Debug,
                FramePhase::TimerDispatch,
                0.0,
                None,
                "duan::timer",
                &message,
            );
        }

        for evt in fired {
            match evt.callback {
                TimerCallback::SelfDestruct => {
                    if self.entities.contains_key(&evt.entity_id) {
                        self.command_buffer
                            .push(WorldCommand::Destroy(evt.entity_id));
                    } else if self.logger().enabled(LogLevel::Warn) {
                        let message = format!(
                            "SelfDestruct timer fired but entity {} not found",
                            evt.entity_id
                        );
                        self.emit_at(
                            LogLevel::Warn,
                            FramePhase::TimerDispatch,
                            0.0,
                            Some(evt.entity_id),
                            "duan::timer",
                            &message,
                        );
                    }
                }
            }
        }
    }

    fn spawn_with_pending(&mut self, pending: PendingSpawn) -> EntityId {
        let id = self.allocator.allocate();
        if self.in_step {
            self.command_buffer
                .push(WorldCommand::Spawn { id, pending });
            return id;
        }

        self.spawn_pending_immediate(id, pending);
        self.refresh_stable_snapshot();
        id
    }

    fn spawn_pending_immediate(&mut self, id: EntityId, pending: PendingSpawn) {
        (pending.apply_fn)(id, &mut self.storage);
        self.entities.insert(
            id,
            EntityRecord {
                id,
                lifecycle: Lifecycle::Active,
                tick_fn: pending.tick_fn,
                type_id: pending.type_id,
            },
        );
    }

    pub(crate) fn destroy_immediate(&mut self, id: EntityId) {
        if let Some(rec) = self.entities.get_mut(&id) {
            if !rec.lifecycle.is_alive() {
                return;
            }
            rec.lifecycle = Lifecycle::Destroying;
        } else {
            return;
        }

        self.storage.remove_entity(id);
        self.timer_manager.remove_entity(id);

        if let Some(rec) = self.entities.get_mut(&id) {
            rec.lifecycle = Lifecycle::Destroyed;
        }
    }

    fn destroy_many_immediate(&mut self, ids: &[EntityId]) -> usize {
        let mut destroyed = Vec::new();
        for id in ids {
            let Some(rec) = self.entities.get_mut(id) else {
                continue;
            };
            if !rec.lifecycle.is_alive() {
                continue;
            }
            rec.lifecycle = Lifecycle::Destroying;
            destroyed.push(*id);
        }

        self.storage.remove_entities(&destroyed);
        for id in &destroyed {
            self.timer_manager.remove_entity(*id);
        }
        for id in &destroyed {
            if let Some(rec) = self.entities.get_mut(id) {
                rec.lifecycle = Lifecycle::Destroyed;
            }
        }

        destroyed.len()
    }

    pub(crate) fn refresh_stable_snapshot(&mut self) {
        self.stable_snapshot = Arc::new(self.storage.freeze_visible());
        self.storage.clear_dirty_visible();
    }
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::Domain;
    use crate::event::Event;

    #[test]
    fn test_world_creation() {
        let world = World::new();
        assert_eq!(world.entity_count(), 0);
        assert_eq!(world.time(), 0.0);
    }

    #[test]
    fn test_world_builder() {
        let world = World::builder().time_scale(2.0).paused(true).build();
        assert!(world.is_paused());
        assert_eq!(world.clock.time_scale, 2.0);
    }

    struct Dummy;
    impl Entity for Dummy {}

    #[test]
    fn test_spawn_and_destroy() {
        let mut world = World::new();
        let id = world.spawn::<Dummy>();
        assert!(world.is_alive(id));
        assert_eq!(world.entity_count(), 1);

        world.destroy(id);
        assert!(!world.is_alive(id));
    }

    // ──── 事件系统测试 ────────────────────────────────────────────────────

    struct TestEvent {
        pub value: u32,
    }
    impl Event for TestEvent {
        fn event_name(&self) -> &'static str {
            "test"
        }
    }

    struct EmitDomain {
        pub emit_value: u32,
    }
    impl Domain for EmitDomain {
        type Writes = crate::component_set!();
        type Reads = crate::component_set!();
        type After = crate::domain_set!();
        fn compute(
            &mut self,
            ctx: &mut crate::domain::context::DomainContext<Self>,
            _delta_time: f64,
        ) {
            ctx.emit(TestEvent {
                value: self.emit_value,
            });
        }
    }

    // ──── 测试用具名处理器（框架内部测试的标准写法）─────────────────────────

    use std::sync::{Arc, Mutex};

    struct CollectReaction {
        collected: Arc<Mutex<Vec<u32>>>,
    }
    impl crate::event::Reaction<TestEvent> for CollectReaction {
        fn react(&mut self, ev: &TestEvent, _world: &mut World) {
            self.collected.lock().unwrap().push(ev.value);
        }
    }

    struct CollectObserver {
        collected: Arc<Mutex<Vec<u32>>>,
    }
    impl crate::event::Observer<TestEvent> for CollectObserver {
        fn observe(&mut self, ev: &TestEvent, _world: &World) {
            self.collected.lock().unwrap().push(ev.value);
        }
    }

    struct LogReaction {
        log: Arc<Mutex<Vec<&'static str>>>,
        label: &'static str,
    }
    impl crate::event::Reaction<TestEvent> for LogReaction {
        fn react(&mut self, _ev: &TestEvent, _world: &mut World) {
            self.log.lock().unwrap().push(self.label);
        }
    }

    struct LogObserver {
        log: Arc<Mutex<Vec<&'static str>>>,
        label: &'static str,
    }
    impl crate::event::Observer<TestEvent> for LogObserver {
        fn observe(&mut self, _ev: &TestEvent, _world: &World) {
            self.log.lock().unwrap().push(self.label);
        }
    }

    #[test]
    fn test_reaction_receives_event() {
        let received = Arc::new(Mutex::new(Vec::<u32>::new()));

        let mut world = World::builder()
            .domain(EmitDomain { emit_value: 42 })
            .on::<TestEvent>(CollectReaction {
                collected: Arc::clone(&received),
            })
            .build();

        world.step(0.016);
        assert_eq!(*received.lock().unwrap(), vec![42]);
    }

    #[test]
    fn test_observer_receives_event() {
        let observed = Arc::new(Mutex::new(Vec::<u32>::new()));

        let mut world = World::builder()
            .domain(EmitDomain { emit_value: 7 })
            .observe::<TestEvent>(CollectObserver {
                collected: Arc::clone(&observed),
            })
            .build();

        world.step(0.016);
        assert_eq!(*observed.lock().unwrap(), vec![7]);
    }

    #[test]
    fn test_multiple_handlers_same_event() {
        let log = Arc::new(Mutex::new(Vec::<&'static str>::new()));

        let mut world = World::builder()
            .domain(EmitDomain { emit_value: 1 })
            .on::<TestEvent>(LogReaction {
                log: Arc::clone(&log),
                label: "reaction_1",
            })
            .on::<TestEvent>(LogReaction {
                log: Arc::clone(&log),
                label: "reaction_2",
            })
            .observe::<TestEvent>(LogObserver {
                log: Arc::clone(&log),
                label: "observer_1",
            })
            .build();

        world.step(0.016);
        let entries = log.lock().unwrap();
        assert_eq!(*entries, vec!["reaction_1", "reaction_2", "observer_1"]);
    }
}
