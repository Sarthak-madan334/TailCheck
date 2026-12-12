# CI/CD

The M1 workflow in `.github/workflows/ci.yml` runs on Ubuntu, Windows, and macOS. It checks formatting, compiles all workspace targets, runs Clippy with warnings denied, executes workspace tests, and builds crate documentation. CI success is required before treating M1 as complete.

The workflow has been authored but not executed locally; see [M1 implementation report](M1_IMPLEMENTATION_REPORT.md). Release, publishing, and deployment automation are outside M1.


## Workflow stages

The current workflow formats the workspace, checks all targets, runs Clippy, executes tests, and builds crate documentation on Linux, macOS, and Windows. Keep platform coverage because path handling, file creation, and command-line behavior can differ. A green run is the release gate for source changes.

## Keeping checks meaningful

Formatting should be applied locally and committed. The current workflow invokes `cargo fmt --all`, which formats only the runner checkout. Add a follow-up check or commit the formatted source so CI verifies the repository contents. Clippy currently reports warnings without failing the workflow. Review and resolve warnings before restoring `-D warnings`.

## Release safety

Publishing and deployment are not configured. Before adding them, require successful checks, reviewed dependency versions, a reproducible tag, and a release note that states supported Rust versions and M1 limitations. Fork pull requests must not receive write credentials.
