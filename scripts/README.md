# Scripts

- `packages.json`: single source of truth for the Rust verification matrix. Each entry records the package name, path, test arguments, and whether the package runs `cargo doc`.
- `verify-rust.ps1`: reads `packages.json`, checks that the matrix covers every package directory, and runs fmt, clippy, test, build, and optional doc checks. The runtime package uses `cargo test --lib --tests --all-features` so regular tests do not execute Criterion bench targets in test mode.
