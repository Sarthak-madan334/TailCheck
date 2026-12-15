# TailCheck v0.1.0 Release Checklist

Updated: 2026-12-15. See [the M1–M4 audit snapshot](M4_FULL_AUDIT_REPORT.md), [release evidence](V0.1.0_RELEASE_READINESS.md), and the release workflow in `.github/workflows/release.yml`.

## Closed in the release-readiness follow-up

- [x] Adopt the user-selected MIT license; add `LICENSE` and Cargo license/repository/description metadata.
- [x] Select standalone GitHub Release binaries as the distribution format. Keep internal workspace crates unpublished; do not represent `cargo package --workspace` as the release artifact.
- [x] Add Linux, Windows, and macOS binary archive/checksum automation, restricted to published Releases.
- [x] Add an MSRV CI job for Rust 1.85 and keep the stable multi-platform check matrix.
- [x] Resolve lockfile MSRV drift (`proptest` 1.11.0 and `sprs` 0.11.4); Rust 1.85 workspace check and tests pass locally.
- [x] Add a repeatable CLI benchmark harness that checks deterministic JSON output and reports runtime and sampled process working set.
- [x] Record a single-case Linux release-build smoke baseline and its environment/measurement limits in [V0.1.0_RELEASE_READINESS.md](V0.1.0_RELEASE_READINESS.md).
- [x] Record a nine-fixture smoke matrix across the three dependence tiers, with repeated deterministic output hashes, medians, p95, and peak RSS.
- [x] Independently check sequential unrestricted/independent bounds and shared-resource mixture bounds with exact rational calculations.
- [ ] Add hosted cross-platform packaging smoke checks and verify extracted binaries on Linux, Windows, and macOS.
- [x] Expand regression cases for traversal, UNC/absolute/drive paths, NUL, forbidden characters, length limits, and cross-platform separator normalization.
- [x] Add a repository security disclosure policy and document that private vulnerability reporting must be enabled in repository settings.
- [x] Correct the demo walkthrough's stale claim that the analyzer only validates configuration.

## Required before publishing v0.1.0

- [ ] All checks on the final release branch and the release-readiness PR pass, including Rust 1.85, Linux, Windows, and macOS.
- [ ] Confirm private vulnerability reporting is enabled in GitHub repository settings.
- [ ] After the cross-platform packaging smoke passes, create a draft release for the candidate tag and manually run the workflow from `main`; inspect every draft asset/checksum and verify clean installs on all supported platforms before publishing.
- [x] Complete a representative fixture smoke matrix and archive environment, inputs, runtime, peak-memory measurements, and deterministic output hashes. Generated scale sweeps remain needed before making general performance claims.
- [ ] Obtain a second-person independent review of the probability operators, LP certificates, resource-group mixture bounds, and hostile inputs. The exact-arithmetic spot checks and existing independent small-model oracles are finite evidence, not a universal proof or a substitute for another reviewer.
- [ ] Run the documented CLI and demo from a clean checkout and verify install/uninstall instructions.
- [ ] Publish a release note that states the supported model shapes, conditional assumptions, unsupported cases, and Rust MSRV.

## Current disposition

**NOT READY TO PUBLISH YET.** PR #27 merged and its 9 checks passed. Rust 1.85 tests, audit, strict Clippy, local install/build, representative synthetic fixture measurements, deterministic-output hashes, and exact-arithmetic spot checks are recorded. The new hosted package smoke is pending; repository private reporting needs confirmation; actual release-tag assets need a pre-publication run; and a second reviewer must examine the mathematics. Do not publish v0.1.0 until those gates are recorded.
