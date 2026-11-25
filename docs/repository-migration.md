# Repository Migration Record

> Historical record: after the library-surface redesign, the five implementation crates below were merged into `duan` and `duan-cli`. The paths and package list in this file describe the earlier one-shot repository migration, not the current public package surface.

- Date: 2026-11-25
- Core repository: `E:\Repositories\projects\Zoranner\duan-simulate` (migrated in place)
- Editor repository: `E:\Repositories\projects\Zoranner\duan-editor` (separate)
- Old package clones: `E:\Repositories\projects\Zoranner\duan-old-packages-2026-11-25`
- Remote cutover: not performed; no push, tag, archive, or publish

## Imported History

| Source repo | Commit | Target |
| --- | --- | --- |
| `duan-simulate` parent | `99cd5ad0268f7d90b98f834c06a0e9eb3fde0215` | core repository history |
| `duan` | `3fca765478b0c4ed2191c8781cfadb86e4610a91` | `crates/duan` |
| `duan-runtime` | `9a668c4bb1778d2fa77b421e460467dae1498ead` | `crates/duan-runtime` |
| `duan-macros` | `b031dd7cbc658bad57d059b6d4e18026662f7b63` | `crates/duan-macros` |
| `duan-catalog` | `d51035057017b7a0e3173d1c931737281d499d90` | `crates/duan-catalog` |
| `duan-scenario` | `9c7294315ac6502ab2d1f26b2048e45e66e90024` | `crates/duan-scenario` |
| `duan-runner` | `84d315c18c3fc128225ef417773984593add3a48` | `crates/duan-exec` |
| `duan-build` | `ad17e25e2599b3d975f04f73fe29d2b480ef2102` | `crates/duan-build` |
| `duan-cli` | `370b41208a4281f8bdd7436cb0e48e2e523757d5` | `crates/duan-cli` |
| `duan-editor` | `2b8cf517b8a530247219859393a6fdbbbc06fc05` | separate `duan-editor` repository |

## Local Result

- The core repository no longer registers package submodules and no longer tracks `.gitmodules`.
- The eight Rust package histories were imported with `git subtree` under `crates/*`; the editor was kept outside the workspace.
- The core repository has one root `Cargo.toml`, one `Cargo.lock`, one `rust-toolchain.toml`, and one CI entry.
- `duan-runner` was renamed to `duan-exec`; its public execution types are `Executor`, `ExecError`, and `ExecResult`.
- Runtime demos moved to `examples/runtime/*`; scenario projects remain under `examples/scenarios/*`.
- The old package clones remain available at the recovery path above until remote cutover is explicitly authorized.

## Cutover Boundary

Local code migration and verification do not authorize remote repository renaming, archival, pushing, tagging, or publishing. Those actions require a separate explicit request.

## Packaging Boundary

After the library-surface redesign, the publishable framework packages are `duan-macros`, `duan`, and `duan-cli`. Earlier leaf-crate packaging attempts are historical and are not the current publish surface.
