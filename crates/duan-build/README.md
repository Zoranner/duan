# DUAN Build

`duan-build` owns build-facing planning APIs for generated runner projects.

Current scope:

- convert a validated scenario manifest into a `BuildPlan`;
- normalize runner crate names and selected package dependencies;
- write the generated runner project.

It does not yet own build cache keys, delivery build support, package installation, lock files, or runtime execution.
