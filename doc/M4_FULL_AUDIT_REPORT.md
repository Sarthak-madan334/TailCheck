# TailCheck M1–M4 Pre-Release Audit

Audit date: 2026-12-14
Review branch: `audit/m4-pre-release-fixes`, based on `origin/main` at `c491769` (merged M4 PR #25).

## M2 release verification follow-up (2026-12-15)

Verification revision: `0fff60d1b88dd4ed352d0044daf8c695ddff8a74` (parent of the report-only verification commit on `audit/m2-release-verification`). Commands ran in WSL2 Ubuntu, host `x86_64-unknown-linux-gnu`, with `rustc 1.100.1 (20ddd0171 2026-11-25)`, Cargo 1.100.1. The configured CI separately declares MSRV 1.85.0 and stable quality jobs on Ubuntu, Windows, and macOS; hosted results for this revision are pending.

| Verification | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo check --workspace --all-targets --locked` | PASS |
| `cargo test --workspace --locked` | PASS; unit, integration, and doc tests passed |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | PASS |
| `cargo test --workspace --doc --locked` | PASS |
| `cargo doc --workspace --no-deps --locked` | PASS |
| `cargo build --workspace --release --locked` | PASS |
| CLI valid fixture: unrestricted analysis of `single_dependency.toml` | PASS verdict, exit 0, JSON valid=true and analysis_performed=true |
| CLI invalid fixture: `invalid_probability.toml` | INVALID diagnostic `TCC014`; command exit 0 (validation diagnostics are represented in JSON, not an analysis failure exit code) |
| PASS/FAIL/INCONCLUSIVE/UNSUPPORTED/INVALID CLI fixture matrix | PARTIAL: PASS, INCONCLUSIVE, and INVALID covered by existing CLI tests/fixtures; FAIL by existing test; no dedicated CLI UNSUPPORTED JSON/exit-code fixture found in this verification |
| Advisory DB scan and targeted adversarial resource suite | NOT RUN in this follow-up; prior report records the advisory scan, and existing tests cover configured limits/depth guards, but this run did not independently rerun those checks |
| Native Windows/macOS validation | NOT RUN locally; CI matrix configured, hosted checks pending |

This evidence confirms the configured Linux workspace checks at the listed revision. It does not close the release blockers below or certify cross-platform readiness. The report-only commit follows the tested revision, so rerun the suite if implementation files change.

> This is the M1–M4 audit snapshot before the release-readiness follow-up. Packaging and license decisions were subsequently addressed in [V0.1.0_RELEASE_READINESS.md](V0.1.0_RELEASE_READINESS.md); consult the current [release checklist](RELEASE_CHECKLIST.md) for the live disposition.

## Executive summary

**Verdict: NOT READY FOR RELEASE.** This follow-up fixed a cross-platform Git configuration path validation bypass, corrected outdated M4 claims in the README, and added Cargo version requirements to internal path dependencies. The full local Linux suite passes under WSL, including tests, docs, strict Clippy, release build, and the dependency advisory scan. A Cargo package dry run still fails because workspace crates are marked `publish = false` and a package depends on internal crates unavailable from crates.io. No license/distribution policy is documented, mathematical assurance is not exhaustive, and the repository has no reproducible benchmark implementation. Those are material pre-release issues; this report does not certify the release as ready.

Findings: **3 confirmed** (1 security validation defect fixed, 1 material documentation defect fixed, 1 packaging defect partially fixed). Security: **High 0, Medium 1, Low 0**; the medium finding is resolved in this branch. Mathematical soundness defects confirmed: **0** in this focused review (not proof of absence). RAM/runtime improvements measured: **none**.

## Scope and limitations

Reviewed the workspace architecture, Rust sources, tests/examples inventory, Cargo manifests/lockfile, README, 35 `doc/` Markdown files, three GitHub workflow files, and recent Git history. Targeted math review covered the three tier dispatches, LP termination/certificate handling, outward-rounded risk-delta interval, and endpoint regression classifications. Targeted security review covered Git subprocess setup, path validation, and configured resource bounds.

This is not a formal proof or exhaustive re-derivation of every operator, LP tolerance, or threat scenario. Existing independent small-model oracles are described in `doc/TESTING_STRATEGY.md`; their full workspace test suite passed, but finite examples do not prove universal correctness. No benchmark harness was found, so no before/after performance claims are made. The existing untracked `.tokguard/` directory was preserved and excluded from this work.

## M1–M4 status matrix

| Area | Status | Evidence and remaining work |
|---|---|---|
| M1 DSL, IR, contracts, validation | PARTIALLY IMPLEMENTED | Versioned parsing, graph validation, limits and example tests exist; fuzzing and exhaustive acceptance mapping remain. |
| M2 outcome-aware probability engine | PARTIALLY IMPLEMENTED | Independent small-model enumerator and operator tests pass; all mathematical cases are not exhaustively proven. |
| M3 independence tier | PARTIALLY IMPLEMENTED | Explicit assumption tier and conservative evidence fallbacks; independence remains a supplied assumption. |
| M3 resource-group tier | PARTIALLY IMPLEMENTED | Supports documented direct-call root fan-out shapes; unsupported nested dependence remains explicit. |
| M3 unrestricted tier/LP | PARTIALLY IMPLEMENTED | Capped finite LP with certificate checks and conservative fallback; no external second solver proof performed. |
| SLO verdicts and regressions | PARTIALLY IMPLEMENTED | Bound comparisons, separate endpoint/regression classification, outward interval arithmetic, and boundary tests exist and pass; no formal proof. |
| Load-scoped contracts | PARTIALLY IMPLEMENTED | Load/provenance validation exists; no queueing model, and broader downstream load impact remains limited. |
| M4 Git and regression analysis | PARTIALLY IMPLEMENTED | Immutable revisions and config snapshots are compared; path guard fixed here. Full adversarial Git matrix and ambiguous-match analysis remain. |
| Security/resources | PARTIALLY IMPLEMENTED | Bounded Git output/time and analyzer limits; advisory scan passes. Fuzzing and broad hostile-input tests remain. |
| CI/workflows | PARTIALLY IMPLEMENTED | Pinned actions and read-only top-level permissions; hosted CI for this follow-up PR is pending. |
| Performance | UNTESTED | No benchmark implementation; no verified memory or execution-time optimization. |
| Release packaging | BLOCKED | Release build works, but Cargo packaging fails for unpublished internal crates; release artifact and license policy are undefined. |

Completion percentage is **not defensibly quantifiable**: repository requirements are not a weighted set of atomic acceptance criteria. A numeric percentage would imply false precision.

## Findings

### AUD-SEC-001 — Backslash traversal bypass in Git snapshot path validation

- **Severity:** Medium
- **Affected:** `crates/tailcheck-cli/src/git.rs`, `validate_relative_path` and `Repository::read_blob`.
- **Root cause:** Host-native path components were validated before backslashes were normalized to Git `/` separators. On Unix, `..\\secret.toml` was accepted as one normal component, then converted into `../secret.toml`.
- **Impact:** Bypassed the repository-relative path guard and allowed unintended commit-tree object selection. This did not demonstrate arbitrary host filesystem disclosure; Git object lookup is scoped to the selected commit.
- **Reproduction:** Before the fix, call `validate_relative_path(Path::new("..\\secret.toml"))` on Unix.
- **Fix:** Normalize slash direction first, then reject absolute paths and non-normal components; retain length, colon and NUL checks.
- **Regression test:** `rejects_paths_that_escape_the_repository` covers slash/backslash traversal, nested traversal, absolute and drive paths, and valid nested config paths. Test passes under WSL Linux.
- **Status:** Fixed and tested.

### AUD-DOC-001 — README described implemented M4 as planned

- **Severity:** Low
- **Affected:** README status, capability plan, CLI description, and implementation status.
- **Root cause/impact:** README still called Git revision comparison planned after M4 shipped, creating an inaccurate feature description.
- **Fix:** README now accurately identifies M1–M4 support and states the supported Git snapshot behavior and limitations.
- **Regression test:** Manual docs review; `git diff --check` passes with `core.whitespace=cr-at-eol` for this CRLF Windows checkout.
- **Status:** Fixed.

### AUD-PKG-001 — Cargo packaging policy and internal dependencies are unresolved

- **Severity:** Medium (release readiness)
- **Affected:** Internal crate dependency declarations and workspace package policy.
- **Root cause:** Local path dependencies had no version requirement. Adding `version = "0.1.0"` fixes that manifest defect, but `cargo package --workspace --locked --no-verify --allow-dirty` then fails resolving the `publish = false` internal crate from crates.io.
- **Impact:** Workspace crates cannot be verified for crates.io publication as currently configured. Binary release could be a valid alternative, but the repository has no defined release artifact or installation flow. Cargo also warns that package metadata (including license) is absent.
- **Fix applied:** Explicit version requirements added for internal path dependencies across the workspace.
- **Reproduction:** Run the cargo package command above; it packages `tailcheck-ir`, then fails resolving it for `tailcheck-contracts` from crates.io.
- **Status:** Partially fixed. Choose and document binary versus crate distribution, metadata, and license policy before release. No license was invented in this change.

## Mathematical, security, and performance review

- M3 analysis widens request-mix profiles and empirical/measured evidence without confidence bounds to `[0,1]`, avoiding false precision.
- LP handling checks solver termination and certificates; solver/certificate failures are surfaced as unsupported/inconclusive. This focused review did not independently validate every dual certificate/tolerance against another solver.
- Nested dependent shapes remain explicitly unsupported. They must not be represented as definitive PASS/FAIL.
- M4 risk deltas implement `[Lh-Ub, Uh-Lb]` with outward rounding; identical bounds have an exact zero special case. Endpoint SLO compliance remains distinct from regression status.
- Git commands use argument vectors, bounded output/time, and disable external diff/textconv for changed-file listing. The path validation defect above was fixed.
- CI uses SHA-pinned actions and read-only `contents` permissions at workflow scope. No hosted result for this follow-up revision is claimed yet.
- No benchmark implementation was found. RAM/time improvements and before/after measurements: **none**.

## Checks run

All Rust commands below ran from the repository in WSL Linux unless noted.

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | PASS |
| `cargo check --workspace --all-targets --locked` | PASS |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | PASS |
| `cargo test --workspace --locked` | PASS; all workspace unit/integration tests passed |
| `cargo test --workspace --doc --locked` | PASS |
| `cargo build --workspace --release --locked` | PASS |
| `cargo doc --workspace --no-deps --locked` | PASS |
| `cargo test -p tailcheck-cli rejects_paths_that_escape_the_repository --locked` | PASS |
| `cargo audit` | PASS; advisory DB loaded and 106 locked dependencies scanned, no advisories reported |
| `cargo package --workspace --locked --no-verify --allow-dirty` | BLOCKED; AUD-PKG-001 |
| `git diff --check` | PASS with `-c core.whitespace=cr-at-eol` on Windows CRLF checkout |

The native Windows toolchain is misconfigured (`link.exe` resolves to MinGW), but WSL supplied a working Linux linker and allowed the full suite to run. The GNU Windows cross-toolchain's `dlltool` also fails to create import libraries. Hosted Windows/macOS/Linux CI will provide additional platform evidence once the PR is pushed.

## Changed files

- `crates/tailcheck-cli/src/git.rs` — normalized and validated Git paths; traversal regression cases.
- Internal crate `Cargo.toml` files — explicit versions on local path dependencies.
- `README.md` — corrected M4 capability/status descriptions.
- `doc/M4_FULL_AUDIT_REPORT.md` — current findings and validation evidence.
- `doc/RELEASE_CHECKLIST.md` — release gates and remaining actions.

## Remaining release blockers

1. Decide/document distribution format, package metadata and licensing; resolve the Cargo packaging policy accordingly.
2. Obtain hosted multi-platform CI results for the PR revision.
3. Complete a separate, deeper mathematical audit of operators and LP certificates, including adversarial numerical cases.
4. Build and run reproducible benchmarks with peak-memory and runtime measurement; no performance improvement is currently verified.
5. Expand hostile Git/config/resource tests (symlinks, worktrees, shallow history, rename/delete, malformed/deep input and resource limits).
6. Validate clean-checkout onboarding and demonstration scenarios.
7. Keep unsupported nested dependence, queueing, Python parsing, telemetry, replay and repair clearly scoped outside M1–M4.

## Release verdict

**NOT READY FOR RELEASE** — the full local test suite, build, docs, static checks, and advisory scan pass, and the path validation/documentation defects are fixed. Release distribution/license policy is unresolved, package verification fails under the current unpublished-crate setup, independent mathematical assurance is incomplete, benchmarks are absent, and hosted cross-platform CI for this PR has not run yet. Do not release v0.1.0 until these are closed or the release scope is explicitly narrowed and revalidated.
