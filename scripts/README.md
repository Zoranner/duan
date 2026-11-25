# Scripts

- `check-metadata.ps1`: verifies that every publishable crate declares `license`, `repository`, and `rust-version`, and ships a `LICENSE` file.
- `verify.ps1`: runs the workspace-wide Rust gate: feature profiles, formatting, Clippy with warnings denied, tests, and documentation.
- `verify-examples.ps1`: validates both scenario examples, generates and builds their runners, executes them, and requires each run to report `status: Executed`.

Both scripts resolve the repository root from their own location and can run from any working directory.
