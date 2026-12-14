# TailCheck v0.1.0 Release Checklist

Audit snapshot: 2026-12-14, branch `audit/m4-pre-release-fixes`.

## Verified

- [x] M1–M4 implemented support and unsupported shapes are documented.
- [x] Git path traversal guard normalizes separators before validation; regression test passes.
- [x] README M4 status corrected.
- [x] Cargo manifests declare versions for internal path dependencies.
- [x] `cargo fmt --all -- --check` passes.
- [x] Workspace/all-target `cargo check` and strict Clippy pass.
- [x] Workspace unit/integration and doc tests pass under WSL Linux.
- [x] Workspace release build and docs pass.
- [x] `cargo audit` scanned 106 locked dependencies with no advisories reported.
- [x] Git whitespace check passes with Windows CRLF treated as line endings.

## Still required before public release

- [ ] Resolve Cargo package verification and choose crate publication vs standalone binary distribution.
- [ ] Decide and add license/package metadata; no license choice is assumed in this PR.
- [ ] Obtain hosted Linux/macOS/Windows CI results for the final PR revision.
- [ ] Complete deeper independent review of supported probability operators, LP certificates and adversarial numerical cases.
- [ ] Add/run reproducible performance benchmarks that report runtime and peak memory; no improvement is claimed yet.
- [ ] Expand hostile Git, parser, and resource-exhaustion tests.
- [ ] Validate MSRV, documented CLI usage, demo scenarios, and clean-checkout onboarding.
- [ ] Perform final release review after these gates close.

## Current disposition

**NOT READY FOR RELEASE.** Local functional/static checks and dependency audit pass, but distribution/license policy, package verification, complete independent math assurance, benchmark evidence, and hosted cross-platform CI remain open. See [M4 full audit report](M4_FULL_AUDIT_REPORT.md).
