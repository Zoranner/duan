# DUAN

DUAN is a Rust-first simulation platform for complex rule-driven worlds.

It is built for systems where many objects evolve over time, rules need clear authority, and repeated runs must stay explainable and reproducible. Entities express intent, domains decide facts, and events record what happened.

DUAN does not turn simulation logic into a DSL. Business behavior stays in Rust packages. Scenario files assemble existing packages, entities, component values, domains, reactions, run options, and outputs.

## Use DUAN

Add the platform library:

```toml
[dependencies]
duan = "0.1"
```

Runtime-only projects can disable optional capabilities:

```toml
[dependencies]
duan = { version = "0.1", default-features = false }
```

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
│   ├── duan/                 # public library
│   ├── duan-macros/          # internal proc-macro package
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

Use `scripts/verify.ps1` for the workspace-wide feature, formatting, Clippy, test, and documentation gate. Use `scripts/verify-examples.ps1` to validate, generate, build, and execute both scenario examples and require each run to report `status: Executed`.

`crates/duan` is the only public library. It contains `runtime`, `scenario`, `packages`, and `execution` modules; `macros` is an optional feature backed by the internal `duan-macros` package.

The name boundary is deliberate: `duan` is the library and installed command, `duan-macros` is a proc-macro implementation detail, and `duan-cli` is the binary package.

CLI actions are explicit:

```text
duan validate <scenario>
duan install <scenario>
duan generate <scenario>
duan build <scenario>
duan run <scenario>
duan inspect <package>
duan deliver <scenario> --runner-binary <path> --out <dir>
```

Run `duan install <scenario>` before the first generate or after changing package requirements. It resolves registry packages and writes `duan.lock`; `duan generate` reads that lock without accessing the network.

`runner` is the generated Cargo project/executable under `.duan/build/runner`; it is not a library module or command group.

Example simulation capabilities live under `examples/packages/` as ordinary Cargo packages. Scenario examples live in `examples/scenarios/<name>/scenario.duan` project directories, which hold package locks, assets, run outputs, and generated `.duan/**` caches.

DUAN packages are Rust Cargo packages. The Cargo `package.name` is the DUAN package id, for example `example-freefall-physics`. Package item ids use `<package-id>/<id>`, for example `example-freefall-physics/position-2`.
