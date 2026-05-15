# DUAN Build

`duan-build` owns build-facing planning APIs for generated runner projects.

Current scope:

- convert a validated scenario manifest into a `BuildPlan`;
- normalize runner crate names and selected package dependencies;
- write the generated runner project through `duan-runner-generator`.

It does not yet own Cargo build orchestration, build cache keys, delivery build support, package installation, lock files, or real runtime execution.
