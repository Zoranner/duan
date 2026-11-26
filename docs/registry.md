# Cargo Registry

DUAN publishes `duan-macros`, `duan`, and `duan-cli` to crates.io. There is no private DUAN package registry.

## Install flow

Scenario projects install registry packages before generating a runner:

```text
duan install examples/scenarios/<name>/scenario.duan
duan generate examples/scenarios/<name>/scenario.duan
duan build examples/scenarios/<name>/scenario.duan
```

`duan install` resolves versions through Cargo, downloads the crates, and writes `duan.lock`. A crates.io package declares `version` and omits `registry`; the lock records the source as `registry:default`. `duan generate` reads the locked versions and writes the generated runner without a registry configuration in this case.

Authentication is handled by Cargo. DUAN does not read or store registry tokens; publishing uses `CARGO_REGISTRY_TOKEN`.

Custom registries remain an optional CLI capability for third-party packages: set `registry` on a package and provide the index in the scenario project's `.cargo/config.toml` or with `--registry NAME=INDEX`. DUAN's own packages do not use this path. DUAN does not read global Cargo configuration for explicit registry indexes.

`duan generate` writes a generated runner's `.cargo/config.toml` only when the lock contains an explicit custom registry. A lock with more than one custom registry is rejected until generated runners support per-package registry selection.

## Release workflow

`.github/workflows/release.yml` runs only when a `v*` tag is pushed. It
reuses `.github/workflows/verify.yml`, validates the tag against the
`duan-macros`, `duan`, and `duan-cli` package versions, then publishes to
crates.io in dependency order:

```text
duan-macros
    ↓
duan
    ↓
duan-cli
```

Configure the repository or organization secret `CARGO_REGISTRY_TOKEN`
before using the workflow. The `cargo-publish` environment can require
reviewers for the release jobs. A version that already exists on crates.io
is skipped, so rerunning a failed release is safe.

After publishing, the workflow creates or updates the GitHub release page
with the title `Duan <version>` and an empty body. It does not write release
notes or change release assets.

Normal pushes and pull requests do not run CI; use the manual `verify`
dispatch for ad-hoc verification.
