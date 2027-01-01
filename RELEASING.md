# Releasing Repertoire

1. Review the public API, behavior changes, dependencies and license. Use a new minor
   version for an incompatible change before 1.0. Document how callers can migrate.
2. Update the version in both manifests and regenerate `Cargo.lock` with
   `cargo generate-lockfile --offline`. Run the [contribution checks](CONTRIBUTING.md#run-the-checks).
3. Review the `include` list in `Cargo.toml` and the diff from the previous release.
   Confirm that the case table and documentation describe the packaged implementation.
4. On the reviewed commit, run `python tools/check.py --release`. A release build requires
   a clean tree. Tag the approved commit with `v` followed by the exact package version.
5. The check workflow verifies a matching tag on all supported runners. It prepares the
   source package, case table and SHA-256 manifest as a downloadable workflow artifact
   after the matrix passes. Check the contents before attaching them to a GitHub release.

The workflow has read-only repository permissions. Publishing a release is a separate
maintainer action. The package is distributed as a source archive preserving the Git revisions and lockfile.
