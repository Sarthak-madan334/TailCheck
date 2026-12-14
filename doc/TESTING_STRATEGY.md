# M1 testing strategy

M1 includes unit tests for identifiers and graph cycles, probability normalization, DSL lowering and strict schema behavior, and CLI initialization. Integration fixtures cover the supported operation patterns and invalid configurations. Property tests exercise identifier serialization and path-like identifier rejection. CI runs format, compile, lint, test, and documentation checks across three operating systems.

The M1 suite and workspace verification have been run locally using the Rust toolchain available through WSL. Results for the latest audit run are recorded in [M3 implementation report](M3_IMPLEMENTATION_REPORT.md). Hosted CI remains a separate check; tests cover only declared behaviors and do not establish agreement with production traffic.


## M1 checks

Unit tests cover ID validation, graph cycles, contract probability totals, parser limits, strict fields, operation lowering, and CLI file behavior. Integration fixtures cover every supported operation pattern and representative invalid inputs. Property tests exercise identifier encoding and rejection of path-like IDs.

## Later correctness tests

Probability analysis uses an independent M2 enumerator, edge cases at zero and one, and mass-preservation checks. Dependence validation includes exhaustive small Bernoulli Fréchet cases and finite joint-LP comparisons to exact two-event intersection/union bounds over a probability grid. Resource-group validation includes a compatible multi-group mixture and rejection of an incompatible marginal. Extend these oracles as supported model sizes grow.

## CI and evidence

CI currently formats, compiles, lints, tests, and builds docs on three operating systems. Keep the reference simulator independent. Record failures and limitations accurately. A passing test suite verifies only the covered behaviors and does not prove the model matches production.

## M2 correctness evidence

Deterministic tiny-model enumeration checks sequential and parallel composition, mixtures, finite repeats, retries with backoff and a deadline, timeouts, and hedges against the analyzer's outward probability bounds. The reference model enumerates raw `(duration, outcome, probability)` atoms and implements outcome precedence and operator rules directly; it does not call analyzer PMF composition, mixing, retry, hedge, or lowering helpers. Unit cases also cover branch weights, shared conditions, retry stopping and exhaustion, timeout boundaries, hedge winners and failures, zero weights, invalid probability mass, nonfinite inputs, unsupported policies, and resource caps. CLI tests distinguish validation, inconclusive missing assumptions, and PASS under explicit independence. CI runs format, check, warnings-denied Clippy, tests, and docs on the configured matrix.

## Current M3 unrestricted-bound evidence

An independent finite enumeration covers every non-empty support of three Bernoulli event bits with uniform atom weights. For each resulting joint distribution, the union probability is checked against the event-marginal Fréchet/union interval. A separate 20-call synthetic fan-out fixture checks the `.5%` lower and `10%` upper headline bounds. The LP is checked against exact two-event Bernoulli intersection and union formulas over a five-point marginal grid. Resource-group tests cover a shared slowdown case and multi-group marginal compatibility/rejection; they do not enumerate every latent-state law or validate empirical assumptions.
