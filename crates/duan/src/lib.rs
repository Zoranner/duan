//! User-facing facade crate for DUAN simulation authoring.

pub use duan_macros::{component, domain, entity, event, observer, reaction, Component, Event};
pub use duan_runtime::*;

pub mod catalog {
    pub use duan_catalog::*;
}
