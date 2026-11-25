# Private Cargo Registry

DUAN package distribution uses a private Cargo registry.

Generated runner projects should include a local `.cargo/config.toml` like:

```toml
[registries.duan-private]
index = "sparse+https://registry.example.com/api/v1/crates/"
```

The URL is deployment-specific. This repository intentionally keeps it as documentation rather than an active root Cargo configuration.

## Install flow

Scenario projects install registry packages before generating a runner:

```text
duan install examples/scenarios/<name>/scenario.duan
duan generate examples/scenarios/<name>/scenario.duan
duan build examples/scenarios/<name>/scenario.duan
```

`duan install` resolves versions through Cargo, downloads the crates, and writes `duan.lock`. Registry indexes are read from the scenario project's `.cargo/config.toml` and from `--registry NAME=INDEX`; the flag is intended for temporary overrides, not as the normal project configuration. DUAN does not read global Cargo configuration or provide a default index.

Authentication is handled by Cargo credentials and `CARGO_REGISTRIES_*` environment variables. DUAN does not read or store registry tokens.

`duan generate` reads the locked versions and writes the generated runner's `.cargo/config.toml` only when the lock contains a registry. A lock with more than one registry is rejected until generated runners support per-package registry selection.

## Release workflow

`.github/workflows/release.yml` runs only when a `v*` tag is pushed. It
reuses `.github/workflows/verify.yml`, validates the tag against the
`duan-macros`, `duan`, and `duan-cli` package versions, then publishes in
dependency order:

```text
duan-macros
    ↓
duan
    ↓
duan-cli
```

Configure these repository settings before using the workflow:

- repository variable `DUAN_REGISTRY_INDEX`: the writable sparse registry
  index, including the `sparse+` prefix;
- repository or organization secret `DUAN_REGISTRY_TOKEN`: the token for
  that registry. The `cargo-publish` environment can be configured with
  required reviewers for the release jobs.

The current local `cargo-group` configuration is a pull-side source
replacement. It is not the publish target. Normal pushes and pull requests
do not run CI; use the manual `verify` dispatch for ad-hoc verification.
