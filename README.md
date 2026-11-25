# DUAN

DUAN is a Rust-first simulation platform for complex rule-driven worlds.

It is built for systems where many objects evolve over time, rules need clear authority, and repeated runs must stay explainable and reproducible. Entities express intent, domains decide facts, and events record what happened.

DUAN does not turn simulation logic into a DSL. Business behavior stays in Rust packages. Scenario files assemble existing packages, entities, component values, domains, reactions, run options, and outputs.

## Use DUAN

Runtime users write normal Rust:

```rust
use duan::{ComponentBundle, Entity};

#[derive(Clone, Default)]
struct Position {
    y: f64,
}
duan::reality!(Position);

struct Ball;

impl Entity for Ball {
    fn bundle() -> impl ComponentBundle + Send + 'static {
        (Position { y: 10.0 },)
    }
}
```

Package authors expose reusable components, domains, entities, events, and reactions as Cargo packages. Scenario authors assemble those capabilities into `scenario.duan` projects.

## Read More

Start with:

- [Platform design](docs/platform-design.md)
- [Platform philosophy](docs/platform-philosophy.md)
- [Package authoring](docs/package-authoring.md)
- [Scenario projects](docs/scenario-project.md)
- [Package naming](docs/package-naming.md)

## Layout

```text
duan/
├── Cargo.toml
├── Cargo.lock
├── rust-toolchain.toml
├── crates/
│   ├── duan/                 # user-facing facade
│   ├── duan-runtime/
│   ├── duan-macros/
│   ├── duan-catalog/
│   ├── duan-scenario/
│   ├── duan-exec/
│   ├── duan-build/
│   └── duan-cli/             # binary: duan
├── examples/
│   ├── packages/             # example Cargo packages
│   ├── scenarios/            # scenario.duan projects
│   └── runtime/              # runtime demo crates
├── docs/
├── fixtures/
└── scripts/
```

The core repository is one Cargo workspace with one lock file, one toolchain, and one verification entry. The editor lives in the separate `duan-editor` repository and consumes generated TypeScript contracts; it is not part of this workspace.

Use `scripts/verify.ps1` for the workspace-wide formatting, Clippy, test, and documentation gate. Use `scripts/verify-examples.ps1` to validate, generate, build, and execute both scenario examples and require each run to report `status: Executed`.

`crates/duan` is the user-facing Cargo entry point. It re-exports the runtime, authoring macros, and catalog APIs. `crates/duan-runtime` contains the runtime implementation; its Cargo package name is `duan-runtime` and its library crate is `duan_runtime`. `crates/duan-macros` and `crates/duan-catalog` remain internal framework packages behind the facade.

The name boundary is deliberate: `duan` is the Rust facade crate, `duan-exec` is the scenario execution library, `duan-cli` is the CLI Cargo package, and the installed command exposed by that package is the `duan` binary.

Example simulation capabilities live under `examples/packages/` as ordinary Cargo packages. Scenario examples should converge on `examples/scenarios/<name>/scenario.duan` project directories, which can later hold package locks, assets, run outputs, and generated `.duan/**` caches.

DUAN packages are Rust Cargo packages. The Cargo `package.name` is the DUAN package id, for example `example-freefall-physics`. Package item ids use `<package-id>/<id>`, for example `example-freefall-physics/position-2`.
