//! User-facing facade crate for DUAN simulation authoring.

pub use duan_macros::{component, domain, entity, event, observer, reaction, Component, Event};
pub use duan_runtime::{
    belief, component_set, diagnostics, domain_set, intent, reality, storage, Belief, Component,
    ComponentBundle, ComponentKind, ComponentSet, Domain, DomainContext, DomainSet, Entity,
    EntityContext, EntityId, EntityWritable, Event, Intent, Lifecycle, LogLevel, LogSink,
    LoggerHandle, Observer, Reaction, Reality, Snapshot, Storage, TimeClock, Timer, TimerCallback,
    World, WorldBuildError, WorldBuilder, NAME, VERSION,
};

pub mod catalog {
    pub use duan_catalog::*;
}
