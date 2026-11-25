# DUAN Package Naming

This document defines the package naming rules referenced by [DUAN Platform Long-Term Design](platform-design.md).

DUAN uses Cargo packages as the distribution and dependency boundary. Package names need to describe long-lived responsibilities, not current implementation details or temporary scaffolding.

This document describes the current package boundaries in the core workspace and the rules for adding new packages.

## Naming Rules

- The public library is named `duan`.
- Separate implementation packages use the `duan-*` prefix.
- Names describe product architecture roles, not file formats or one command.
- Example crates use `example-*`, not `examples-*`, because each crate is one package.
- Cargo package names remain kebab-case. Rust crate imports follow Cargo's kebab-to-underscore mapping.
- Scenario item ids still use Cargo package names as package ids.

## Framework Crates

| Package | Location | Role |
| --- | --- | --- |
| `duan` | `crates/duan` | The only public library. Contains `runtime`, `scenario`, `packages`, and `execution` modules. |
| `duan-macros` | `crates/duan-macros` | Internal proc-macro package for authoring macros. |
| `duan-cli` | `crates/duan-cli` | CLI package and binary named `duan`; owns runner generation and build orchestration. |
| `@duan/editor` | separate `duan-editor` repository | Visual authoring and inspection application. It consumes generated TypeScript contracts. |

`duan` is both the library and the installed command name. `duan-macros` is not a user entry point; `duan-cli` is not a library dependency for normal platform users.

## Layering

The dependency direction is:

```text
duan
├─ runtime
├─ scenario
├─ packages -> scenario
├─ execution -> packages + scenario
└─ macros -> duan-macros

duan-cli -> duan (packages + scenario)
duan-editor -> generated TypeScript contracts
```

The macros emit package-facing descriptors and collection hooks without linking the library at compile time. The editor does not depend on Rust crates by path; it consumes JSON and TypeScript artifacts exported from the core repository.

## Current Boundaries

- Keep `duan-macros` as the proc-macro crate and harden diagnostics and generated metadata contracts.
- Keep `duan` as the package author entry point; examples use explicit `duan::{...}` imports and `duan::packages::collect_package!()`.
- Keep runner generation and build orchestration in `duan-cli`.
- Keep scenario execution in `duan::execution`; generated runners use `duan::execution::Executor`.
- Keep `crates/duan/src/runtime` as the runtime implementation directory.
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
