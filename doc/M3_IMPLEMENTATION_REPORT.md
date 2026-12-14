# M3 implementation report

## Status

The M3 dependence engine has been extended with shared slowdown-state modeling and capped joint LP optimization. The milestone is still **NOT READY FOR M4** because dependence-aware composition is limited to direct-call graph shapes and a dependency cannot be conditioned on multiple resource-group factors. The M4 Git/CI integration remains out of scope.

## Implemented functionality

- Preserved M2's explicit independence assertion and conditional verdicts.
- Added `--dependence-tier resource-group` for a root `parallel_all` of direct calls. Resource groups declare explicit conditional independence, slowdown states with probability intervals, and dependencies provide one conditional outcome distribution per state. Calls are conditionally independent within a group and state. Distinct group risks use Fréchet/union bounds.
- Contract validation checks state ranges, state identity consistency, conditional support and probability mass, and existence of shared state weights that preserve each declared marginal. Solver feasibility results are checked against the returned state weights and mixtures. Limits cap slowdown states, per-distribution support, aggregate validation rows, and per-model solver time.
- Added `--dependence-tier unrestricted` finite joint-distribution optimization for direct calls and root sequences/parallel-all groups. Each event lower/upper bound is optimized separately. A checked dual feasible solution provides each one-sided certificate; solver status or a primal feasible point alone is insufficient. Floating-point residual and input probability intervals widen reported bounds.
- Preflight Cartesian support size and aggregate LP work before constructing the optimization model. Models beyond the state cap use sound event-level Fréchet/union bounds. Nested unrestricted graphs remain explicitly unsupported.
- Preserved the selected evidence tier and assumptions in CLI output.

## Mathematical method

For a finite joint model, each atom has a nonnegative probability mass; normalization and marginal equalities constrain the atom masses. Boolean endpoint deadline-miss, latency-miss and unsuccessful-event objectives are optimized separately. The lower bound is certified by a feasible dual of the minimization problem; the upper bound is certified by a feasible dual of the maximization problem. The implementation re-evaluates every dual inequality and objective and widens for floating-point residuals. Invalid, interrupted, non-optimal or unverifiable solves return an inconclusive diagnostic.

The resource-group tier models the mixture of conditional event risks over the declared state probability intervals. For a parallel-all root, conditional independence combines calls inside a group and state. Fréchet/union bounds combine groups, so no independence between distinct resource groups is inferred.

## Independent evidence and fixtures

- Small sequential finite-support test checks the dependent sum LP against the hand-derived `[0, 0.4]` event range.
- Resource-group test checks two calls sharing a 2% slowdown state produce a 2% group miss interval, rather than an independence product.
- TOML fixture demonstrates probability-range uncertainty; invalid fixture moves conditional mass to a duration that cannot preserve the declared marginal.
- Existing independent enumeration, Fréchet enumeration, 20-call fan-out, sequential head/base fixtures, parser adversarial cases and CLI tests remain in the suite.
- The 20-call fan-out preflights above the joint-state cap and uses the analytic `[0.5%, 10%]` fallback rather than allocating more than one million joint atoms.

## Security and resource review

- No unsafe code or native/external solver service was added. `microlp` is a pure-Rust LP dependency.
- Checked multiplication and internal caps prevent oversized Cartesian state allocation. Solver time limits and aggregate work limits fail closed.
- Contract inputs are capped for slowdown states, per-state support, distinct mixture outcomes, model count and total validation rows. Invalid probability ranges, malformed PMFs, mismatched state lists and incompatible marginals are rejected.
- M3 does not infer independence from group identifiers. Unsupported graphs return an explicit unsupported/inconclusive result.
- No peak-RAM or comparative benchmark was measured; no performance improvement is claimed. The large fan-out path avoids LP allocation and retains linear event-bound work.
- Dependency audit and full verification checks must be rerun after the final source changes before marking them passed here.

## Remaining limitations

- Resource-group modeling supports only one resource-group factor per dependency and only a root `parallel_all` of direct calls. A dependency affected by multiple common-mode factors and nested/repeated/grouped operations are unsupported.
- Unrestricted joint optimization handles direct call occurrences in a root call/sequence/parallel-all only. Other dependent operations are unsupported rather than independently convolved.
- Large-support unrestricted models use sound but potentially wide event-level bounds instead of LP bounds.
- Empirical confidence intervals and full uncertainty in conditional outcome probabilities are not represented by this schema. Existing CLI evidence safeguards still widen empirical/measured contracts.
- Full M3 requirements for dependence-aware nested operations, multi-group dependencies, and broader independent-oracle coverage remain open.

## Checks

- `cargo fmt --all -- --check`: passed.
- `cargo check --workspace --all-targets --locked`: passed.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: passed.
- `cargo test --workspace --all-targets --locked`: passed, including 40 analysis unit tests, 13 CLI unit tests, contract validation, parser/example/strict-schema tests, and IR tests.
- `cargo test --workspace --doc --locked`: passed.
- `cargo build --workspace --release --locked`: passed.
- `cargo doc --workspace --no-deps --locked`: passed.
- `cargo audit --file Cargo.lock`: passed with no advisory findings across 106 locked crate dependencies.
- `git diff --check` with CRLF-aware whitespace handling: passed.
- No comparative runtime or peak-RAM benchmark was completed; performance comparisons are not claimed.

## M4 readiness

**NOT READY FOR M4.** The requested slowdown and finite joint LP gaps are implemented for the explicit operation shapes above, with tests and conservative fallbacks. The documented M3 acceptance criteria still include dependency behavior spanning multiple resource groups and broader dependence-aware operation-graph semantics; those remain unsupported, so a ready verdict would overstate the implementation.
