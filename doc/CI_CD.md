# CI/CD

The workflow in `.github/workflows/ci.yml` runs formatting, all-target checking, strict Clippy, workspace tests, and docs on Ubuntu, Windows, and macOS. A Rust 1.85 MSRV job checks and tests the workspace. CI success is required before release.

Tagged GitHub Releases trigger `.github/workflows/release.yml`, which builds standalone CLI binaries on the three hosted platforms and uploads archives with SHA-256 files. The workflow only runs after a release is published and receives write access solely to upload those assets.


## Workflow stages

The CI matrix formats the workspace, checks all targets, runs Clippy, executes tests, and builds crate documentation on Linux, macOS, and Windows. Keep platform coverage because path handling, file creation, and command-line behavior can differ. A green run is the release gate for source changes.

## Keeping checks meaningful

Formatting is checked with `cargo fmt --all -- --check`, and Clippy warnings fail the workflow.

## Release safety

Only the release workflow gets `contents: write`, and only on a published release. Pull request and push workflows retain `contents: read`; fork pull requests receive no write credentials. Publish a GitHub Release after reviewing the release note, dependency audit, and successful CI. The workflow then uploads platform archives and SHA-256 checksums to that release.
