# DUAN Platform Architecture

The long-term platform design is consolidated in [DUAN Platform Long-Term Design](platform-design.md). This architecture note summarizes the main runtime and platform boundaries.

The core repository is one Cargo workspace with three framework packages under `crates/*`: `duan`, `duan-macros`, and `duan-cli`. Examples, runtime demos, documentation, scripts, and fixtures share the same workspace, lock file, toolchain, and CI entry. The editor lives in a separate `duan-editor` repository.

## Runtime Boundary

The runtime is the `duan::runtime` module. User packages import the `duan` library, which also provides `duan::scenario`, `duan::packages`, and `duan::execution` behind feature gates.

`duan::runtime` remains the hot path. It keeps `World::step`, `Belief / Intent / Reality`, `Entity::tick`, `Domain::compute`, `Reaction::react`, storage, snapshots, scheduling, events, and command commit as Rust-first runtime behavior.

The platform layer adds package-facing APIs around the core:

- Package registry.
- Package item metadata collection from Rust annotations.
- Component schema and decode.
- Entity, domain, reaction, and observer factories.
- Scenario manifest parsing and validation.
- Generated runner creation.

Current status: `crates/duan` is the only public library. Examples import macros through `duan::{Component, Event, domain, entity, reaction, ...}` and collect package metadata through `duan::packages::collect_package!()`. `crates/duan-macros` is an internal proc-macro package; `crates/duan-cli` is the command-line package.

## Distribution

Package distribution is based on a private Cargo registry. DUAN does not need a separate default package service.

The target editor flow downloads `.crate` packages and reads generated capability manifests derived from Rust package registration and schema APIs. Source packages do not hand-author metadata files as facts; generated manifests are cache artifacts for inspection, validation, and delivery packaging. Registry package installation, scenario locks, and delivery packaging are implemented; the registry install cache, capability manifests, and editor install flow remain open for the second phase.

Generated runners statically link selected Cargo packages. `duan::execution` exposes `preflight()` for planning and `Executor::execute()` for factory-backed execution; generated runners assemble package factories and step a runtime `World`. Runtime behavior remains compiled Rust.

## Authoring Surface

The intended package authoring surface is macro-assisted Rust, not a scenario or package DSL. Data items such as components and events use derive macros. Behavior items such as entities, domains, reactions, and observers keep explicit Rust trait impls and use attributes only for item ids, read/write sets, event bindings, and package metadata.

Package authors should not maintain a hand-written item list for every package. Annotated items are collected into the current Cargo package metadata, while explicit builder APIs remain available for advanced or generated code.

## Package Naming

Framework naming follows [DUAN Package Naming](package-naming.md). The short `duan` name is the single public library; `duan-macros` and `duan-cli` are implementation/install packages.
