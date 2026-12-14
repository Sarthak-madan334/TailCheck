# TailCheck v0.1.0 Release Checklist

Updated: 2026-12-14. See [the M1–M4 audit snapshot](M4_FULL_AUDIT_REPORT.md) and the new release workflow in `.github/workflows/release.yml`.

## Closed in the release-readiness follow-up

- [x] Adopt the user-selected MIT license; add `LICENSE` and Cargo license/repository/description metadata.
- [x] Select standalone GitHub Release binaries as the distribution format. Keep internal workspace crates unpublished; do not represent `cargo package --workspace` as the release artifact.
- [x] Add Linux, Windows, and macOS binary archive/checksum automation, restricted to published Releases.
- [x] Add an MSRV CI job for Rust 1.85 and keep the stable multi-platform check matrix.
- [x] Resolve lockfile MSRV drift (`proptest` 1.11.0 and `sprs` 0.11.4); Rust 1.85 workspace check and tests pass locally.
- [x] Add a repeatable CLI benchmark harness that checks deterministic JSON output and reports runtime and sampled process working set.
- [x] Record a single-case Linux release-build smoke baseline and its environment/measurement limits in [V0.1.0_RELEASE_READINESS.md](V0.1.0_RELEASE_READINESS.md).
- [x] Expand regression cases for traversal, UNC/absolute/drive paths, NUL, forbidden characters, length limits, and cross-platform separator normalization.
- [x] Add a repository security disclosure policy and document that private vulnerability reporting must be enabled in repository settings.
- [x] Correct the demo walkthrough's stale claim that the analyzer only validates configuration.

## Required before publishing v0.1.0

- [ ] All checks on the final release branch and the release-readiness PR pass, including Rust 1.85, Linux, Windows, and macOS.
- [ ] Confirm private vulnerability reporting is enabled in GitHub repository settings.
- [ ] Run the release workflow on the actual release candidate tag; inspect all archives, binaries, and SHA-256 files, then verify a clean install on each supported platform.
- [ ] Complete the benchmark case matrix in [BENCHMARKS.md](BENCHMARKS.md) and archive environment, inputs, runtime, peak-memory measurements, and output correctness. The included smoke benchmark is not enough for general performance claims.
- [ ] Complete a second-person independent review of the probability operators, LP certificates, resource-group mixture bounds, and hostile inputs. Existing independent small-model oracles are finite test evidence, not a universal proof.
- [ ] Run the documented CLI and demo from a clean checkout and verify install/uninstall instructions.
- [ ] Publish a release note that states the supported model shapes, conditional assumptions, unsupported cases, and Rust MSRV.

## Current disposition

**NOT READY TO PUBLISH YET.** Distribution, license, security policy, release automation, benchmark tooling, MSRV-compatible lockfile, local MSRV tests, and additional path tests are now implemented. Final hosted CI (including Windows), private-reporting setting, actual release-asset smoke test, representative benchmark data, and independent second-person mathematical review remain release gates. Do not publish v0.1.0 until those checks are recorded.
