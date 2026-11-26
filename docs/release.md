# DUAN Release Process

The framework has three publishable packages: `duan-macros`, `duan`, and `duan-cli`. They share one version and are released together.

## Version Policy

All three packages use the workspace version in the root `Cargo.toml`. A release tag must be `v<major>.<minor>.<patch>`, and the tag version must equal the version reported by `cargo metadata` for every publishable package.

Do not publish a partial release. A package that depends on another framework package must wait until that dependency is available on crates.io.

## Pre-Release Gate

Run the local gates from a clean checkout:

```powershell
./scripts/verify.ps1
./scripts/verify-examples.ps1
```

`verify.ps1` checks package metadata and licenses, feature profiles, formatting, Clippy, tests, and documentation. `verify-examples.ps1` validates both example scenarios, regenerates and builds their runners, executes them, and requires an executed result.

Inspect each package before tagging:

```powershell
cargo package --list -p duan-macros
cargo package --list -p duan
cargo package --list -p duan-cli
```

Each package must contain its `Cargo.toml`, `LICENSE`, and source files.

## Publish Order

Publish in dependency order:

```text
duan-macros
    |
duan
    |
duan-cli
```

`duan` depends on `duan-macros`, and `duan-cli` depends on `duan`. Publishing out of order leaves consumers unable to resolve the new version.

The crates.io credentials and installation flow are documented in [Cargo Registry](registry.md).

## Tag Workflow

`.github/workflows/release.yml` runs when a `v*` tag is pushed. It:

- runs the verify workflow;
- parses the tag version;
- checks that `duan-macros`, `duan`, and `duan-cli` all report the same version;
- publishes the three packages to crates.io in dependency order through `.github/workflows/publish-crate.yml`;
- creates or updates the GitHub release page with the title `Duan <version>` and an empty body.

The workflow needs the repository or organization secret `CARGO_REGISTRY_TOKEN`. The `cargo-publish` environment can require reviewers before the publish jobs run. A version that already exists on crates.io is skipped, so rerunning a failed release is safe.

## Clean Checkout

The repository no longer uses package submodules. A clean checkout does not need a bootstrap script:

```powershell
git clone https://github.com/Zoranner/duan-simulate.git
cd duan-simulate
./scripts/verify.ps1
```

The editor is a separate repository and is not part of the framework release train.
