# M3 implementation report

## Status

The M3 dependence engine implements shared slowdown-state modeling and capped joint LP optimization. It is **READY FOR M4 WITH NON-BLOCKING LIMITATIONS**: dependencies may span multiple resource-group factors, while unsupported nested dependent graphs return explicit diagnostics. These limitations do not produce unsupported PASS verdicts. M4 Git/CI integration remains out of scope.

## Implemented functionality

- Preserved M2's explicit independence assertion and conditional verdicts.
- Added `--dependence-tier resource-group` for a root `parallel_all` of direct calls. Dependencies may declare multiple resource-group factors and provide one conditional outcome distribution per joint state assignment. Calls are conditionally independent within each explicitly asserted group/state. Dependencies spanning multiple groups use conservative event bounds; relationships between groups are never assumed independent.
- Contract validation checks state ranges, state identity consistency, conditional support and probability mass, and existence of shared state weights that preserve each declared marginal. Solver feasibility results are checked against the returned state weights and mixtures. Limits cap slowdown states, per-distribution support, aggregate validation rows, and per-model solver time.
- Added `--dependence-tier unrestricted` finite joint-distribution optimization for direct calls and root sequences/parallel-all groups. Each event lower/upper bound is optimized separately. A checked dual feasible solution provides each one-sided certificate; solver status or a primal feasible point alone is insufficient. Floating-point residual and input probability intervals widen reported bounds.
- Preflight Cartesian support size and aggregate LP work before constructing the optimization model. Models beyond the state cap use sound event-level Fréchet/union bounds. Nested unrestricted graphs remain explicitly unsupported.
- Preserved the selected evidence tier and assumptions in CLI output.

## Mathematical method

For a finite joint model, each atom has a nonnegative probability mass; normalization and marginal equalities constrain the atom masses. Boolean endpoint deadline-miss, latency-miss and unsuccessful-event objectives are optimized separately. The lower bound is certified by a feasible dual of the minimization problem; the upper bound is certified by a feasible dual of the maximization problem. The implementation now encloses every dual left-hand sum and objective dot product with outward rounding after each floating-point operation. Small constraint violations are repaired by shifting the normalization dual variable, then the objective is widened in the safe direction. Invalid, interrupted, non-optimal or unverifiable solves return an inconclusive diagnostic.

The resource-group tier models the mixture of conditional event risks over the declared state probability intervals. For a parallel-all root, conditional independence combines calls inside a group and state. When a dependency spans several groups, the implementation takes minimum and maximum conditional event risks across joint state assignments before applying Fréchet/union bounds. This is conservative and can be wide; no dependence between distinct resource groups is inferred.

## Independent evidence and fixtures

- Independent analytical oracle checks LP intersection and union bounds for all 25 pairs of Bernoulli marginals in `{0, .25, .5, .75, 1}`. A separate sequential finite-support case checks the dependent sum LP against the hand-derived `[0, 0.4]` event range.
- Resource-group test checks two calls sharing a 2% slowdown state produce a 2% group miss interval, rather than an independence product.
- TOML fixtures demonstrate probability-range uncertainty and multi-group state factors. Invalid single- and multi-group cases move conditional mass so no allowed state mixture can preserve the declared marginal.
- Existing independent enumeration, Fréchet enumeration, 20-call fan-out, sequential head/base fixtures, parser adversarial cases and CLI tests remain in the suite.
- The 20-call fan-out preflights above the joint-state cap and uses the analytic `[0.5%, 10%]` fallback rather than allocating more than one million joint atoms.

## Security and resource review

- No unsafe code or native/external solver service was added. `microlp` is a pure-Rust LP dependency.
- Checked multiplication and internal caps prevent oversized Cartesian state allocation. Solver time limits and aggregate work limits fail closed.
- Contract inputs are capped for slowdown states, per-state support, distinct mixture outcomes, model count and total validation rows. Invalid probability ranges, malformed PMFs, mismatched state lists and incompatible marginals are rejected.
- M3 does not infer independence from group identifiers. Unsupported graphs return an explicit unsupported/inconclusive result.
- No peak-RAM or comparative benchmark was measured; no performance improvement is claimed. The large fan-out path avoids LP allocation and retains linear event-bound work.
- Dependency audit and full verification were rerun after the final source changes; all passed.

## Remaining limitations

- Resource-group modeling supports up to four resource-group factors per dependency and only a root `parallel_all` of direct calls. Multi-factor dependencies use conservative event bounds rather than joint state-probability optimization. Nested/repeated/grouped dependence-aware operations are unsupported.
- Unrestricted joint optimization handles direct call occurrences in a root call/sequence/parallel-all only. Other dependent operations are unsupported rather than independently convolved.
- Large-support unrestricted models use sound but potentially wide event-level bounds instead of LP bounds.
- Empirical confidence intervals and full uncertainty in conditional outcome probabilities are not represented by this schema. Existing CLI evidence safeguards still widen empirical/measured contracts.
- Nested dependence-aware operations remain unsupported and are reported explicitly. Existing M2 independent composition covers supported operations; M3 unrestricted LP composition remains limited to direct-call/root sequence/root `parallel_all` shapes. M4 should retain these diagnostics and avoid treating unsupported graphs as passing.

## Checks

- `cargo fmt --all -- --check`: passed.
- `cargo check --workspace --all-targets --locked`: passed.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: passed.
- `cargo test --workspace --all-targets --locked`: passed, including 41 analysis unit tests, 14 CLI unit tests, contract validation, parser/example/strict-schema tests, and IR tests. Targeted LP-oracle and multi-group incompatibility tests also passed.
- `cargo test --workspace --doc --locked`: passed.
- `cargo build --workspace --release --locked`: passed.
- `cargo doc --workspace --no-deps --locked`: passed.
- `cargo audit --file Cargo.lock`: passed with no advisory findings across 106 locked crate dependencies.
- `git diff --check` with CRLF-aware whitespace handling: passed.
- No comparative runtime or peak-RAM benchmark was completed; performance comparisons are not claimed.

## M4 readiness

**READY FOR M4 WITH NON-BLOCKING LIMITATIONS.** The shared slowdown and finite joint LP objectives are implemented for the declared supported shapes; multi-group dependencies preserve marginals or are rejected, and cross-group uncertainty uses conservative bounds. Unsupported nested dependent graph shapes fail explicitly, not optimistically. M4 can proceed while carrying these limitations into Git/CI integration and output messaging.
