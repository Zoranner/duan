# Repository Migration Record

- Date: 2026-11-25
- Source root: `E:\Repositories\projects\Zoranner\duan-simulate`
- Target local core root: `E:\Repositories\projects\Zoranner\duan-core-migration`
- Target core remote name: `duan` (fallback: `duan-platform`)
- Target editor remote: `duan-editor`

| Source repo | Branch | Commit | Target |
| --- | --- | --- | --- |
| `duan-simulate` parent | `migration/one-shot` | `99cd5ad0268f7d90b98f834c06a0e9eb3fde0215` | core repository history |
| `duan` | `migration/one-shot` | `3fca765478b0c4ed2191c8781cfadb86e4610a91` | `crates/duan` |
| `duan-runtime` | `migration/one-shot` | `9a668c4bb1778d2fa77b421e460467dae1498ead` | `crates/duan-runtime` |
| `duan-macros` | `migration/one-shot` | `b031dd7cbc658bad57d059b6d4e18026662f7b63` | `crates/duan-macros` |
| `duan-catalog` | `migration/one-shot` | `d51035057017b7a0e3173d1c931737281d499d90` | `crates/duan-catalog` |
| `duan-scenario` | `migration/one-shot` | `9c7294315ac6502ab2d1f26b2048e45e66e90024` | `crates/duan-scenario` |
| `duan-runner` | `migration/one-shot` | `84d315c18c3fc128225ef417773984593add3a48` | `crates/duan-exec` |
| `duan-build` | `migration/one-shot` | `ad17e25e2599b3d975f04f73fe29d2b480ef2102` | `crates/duan-build` |
| `duan-cli` | `migration/one-shot` | `370b41208a4281f8bdd7436cb0e48e2e523757d5` | `crates/duan-cli` |
| `duan-editor` | `master` | `2b8cf517b8a530247219859393a6fdbbbc06fc05` | separate `duan-editor` repository |

The editor repository is not imported into the core workspace. The old package repositories remain intact until the migration and cutover verification pass.
