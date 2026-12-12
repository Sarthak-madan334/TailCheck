# CI/CD

The M1 workflow in `.github/workflows/ci.yml` runs on Ubuntu, Windows, and macOS. It checks formatting, compiles all workspace targets, runs Clippy with warnings denied, executes workspace tests, and builds crate documentation. CI success is required before treating M1 as complete.

The workflow has been authored but not executed locally; see [M1 implementation report](M1_IMPLEMENTATION_REPORT.md). Release, publishing, and deployment automation are outside M1.
