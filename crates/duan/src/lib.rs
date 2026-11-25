//! DUAN simulation platform.
//!
//! The runtime is always available. Scenario parsing, package capabilities,
//! execution, and authoring macros are enabled by Cargo features.

pub mod runtime;

pub(crate) use runtime::engine;

pub use runtime::{
    diagnostics, storage, Belief, Component, ComponentBundle, ComponentKind, ComponentSet, Domain,
    DomainContext, DomainSet, Entity, EntityContext, EntityId, EntityWritable, Event, Intent,
    Lifecycle, LogLevel, LogSink, LoggerHandle, Observer, Reaction, Reality, Snapshot, Storage,
    TimeClock, Timer, TimerCallback, World, WorldBuildError, WorldBuilder, NAME, VERSION,
};

pub use runtime::{component, derive, domain, entity, event, prelude, snapshot, type_set, world};

#[cfg(feature = "scenario")]
pub mod scenario;

#[cfg(feature = "packages")]
pub mod packages;

#[cfg(feature = "execution")]
pub mod execution;

#[cfg(feature = "macros")]
pub use duan_macros::{component, domain, entity, event, observer, reaction, Component, Event};
