# Private Cargo Registry

DUAN package distribution uses a private Cargo registry.

Generated runner projects should include a local `.cargo/config.toml` like:

```toml
[registries.duan-private]
index = "sparse+https://registry.example.com/api/v1/crates/"
```

The URL is deployment-specific. This repository intentionally keeps it as documentation rather than an active root Cargo configuration.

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
