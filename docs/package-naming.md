# DUAN Package Naming

This document defines the package naming rules referenced by [DUAN Platform Long-Term Design](platform-design.md).

DUAN uses Cargo packages as the distribution and dependency boundary. Package names need to describe long-lived responsibilities, not current implementation details or temporary scaffolding.

This document describes the current package boundaries in the core workspace and the rules for adding new packages.

## Naming Rules

- Every framework crate uses the `duan-*` prefix.
- Every framework crate has a role suffix. The core runtime is not exempt.
- Names describe product architecture roles, not file formats or one command.
- Example crates use `example-*`, not `examples-*`, because each crate is one package.
- Cargo package names remain kebab-case. Rust crate imports follow Cargo's kebab-to-underscore mapping.
- Scenario item ids still use Cargo package names as package ids.

## Framework Crates

| Package | Location | Role |
| --- | --- | --- |
| `duan-runtime` | `crates/duan-runtime` | Hot simulation runtime: world, storage, snapshot, entity, domain, event, reaction, scheduler, and command commit. |
| `duan-macros` | `crates/duan-macros` | Proc macros for component/event derives and item metadata attributes. |
| `duan` | `crates/duan` | Thin user-facing Rust facade crate that re-exports stable runtime, macro, and authoring APIs. |
| `duan-catalog` | `crates/duan-catalog` | Package item metadata, schemas, descriptors, generated cache readers, package item collection, and assembly-time registry. |
| `duan-scenario` | `crates/duan-scenario` | Scenario manifest parser and structural validator. |
| `duan-exec` | `crates/duan-exec` | Scenario execution library. `preflight` performs planning; `run` performs factory-backed execution. |
| `duan-build` | `crates/duan-build` | Generated runner creation, Cargo build orchestration, build cache keys, and delivery build support. Cache keys and delivery build support are not closed yet. |
| `duan-cli` | `crates/duan-cli` | CLI Cargo package for command line automation. Its binary command is named `duan`. |
| `@duan/editor` | separate `duan-editor` repository | Visual authoring and inspection application. It consumes generated TypeScript contracts. |

The runtime package name is `duan-runtime`, its library crate is `duan_runtime`, and the source directory is `crates/duan-runtime`. The user-facing `duan` name belongs to the thin Rust facade crate in `crates/duan`. `duan-cli` is the CLI package name, and `duan` is also the CLI binary command name exposed by that package. The core repository is one Cargo workspace; the editor repository is separate.

## Layering

The dependency direction is:

```text
duan-runtime
duan-macros
duan -> duan-runtime, duan-macros, duan-catalog
duan-catalog -> duan-runtime, duan-scenario
duan-exec -> duan-runtime, duan-catalog, duan-scenario
duan-build -> duan-catalog, duan-scenario
duan-cli -> duan-catalog, duan-scenario, duan-build
duan-editor -> generated TypeScript contracts
```

The macros emit catalog-facing descriptors and package collection hooks without linking the catalog crate. The editor does not depend on Rust crates by path; it consumes JSON and TypeScript artifacts exported from the core repository.

## Current Boundaries

- Keep `duan-macros` as the proc-macro crate and harden diagnostics and generated metadata contracts.
- Keep the user-facing `duan` facade as the package author entry point; examples should use explicit `duan::{...}` imports for traits, derives, and attributes, and `duan::catalog::collect_package!()` for package collection.
- Keep runner generation and build orchestration behind `duan-build`; the crate owns the build-plan facade and generated runner writer.
- Keep scenario execution behind `duan-exec`; generated runners depend on `duan-exec` and instantiate `duan_exec::Executor`.
- Keep `crates/duan-runtime` as the runtime implementation directory.
- Keep example packages and runtime demos in the same workspace so one lock file and one verification gate cover them.

## Example Crates

Example package names should use this form:

```text
example-<scenario-or-domain>-<capability>
```

Current example packages:

| Current package | Role |
| --- | --- |
| `example-freefall-physics` | Free-fall physical state components such as position, velocity, collider, and static body marker. |
| `example-freefall-gravity` | Free-fall gravity domain. |
| `example-freefall-objects` | Free-fall entity templates. |
| `example-naval-core` | Shared naval state components such as faction, health, and radar. |
| `example-naval-motion` | Naval movement components and motion/collision domains. |
| `example-naval-combat` | Weapons, combat events, combat domain, and damage reactions. |
| `example-naval-fleet` | Naval fleet entity templates. |

The example packages already use the target names in their Cargo manifests and scenario files.

## Non-Goals

- Do not rename runtime concepts such as `Domain`, `Entity`, `Component`, or `Reaction` as part of crate naming.
- Do not introduce a package service crate by default. Distribution remains Cargo registry based.
- Do not make editor or CLI naming drive core crate names.
