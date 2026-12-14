# M1 testing strategy

M1 includes unit tests for identifiers and graph cycles, probability normalization, DSL lowering and strict schema behavior, and CLI initialization. Integration fixtures cover the supported operation patterns and invalid configurations. Property tests exercise identifier serialization and path-like identifier rejection. CI runs format, compile, lint, test, and documentation checks across three operating systems.

These tests are authored but have not run in the current environment because the Rust toolchain is missing. Their presence is not evidence of passing results. The required verification procedure is recorded in [M1 implementation report](M1_IMPLEMENTATION_REPORT.md).


## M1 checks

Unit tests cover ID validation, graph cycles, contract probability totals, parser limits, strict fields, operation lowering, and CLI file behavior. Integration fixtures cover every supported operation pattern and representative invalid inputs. Property tests exercise identifier encoding and rejection of path-like IDs.

## Later correctness tests

Probability analysis needs exact tiny-model oracles, edge cases at zero and one, and mass-preservation checks. Dependence bounds need exhaustive small joint distributions and tests that exact risk remains inside the reported interval. Git and parser tests need hostile paths, ambiguous matches, unsupported syntax, and resource exhaustion.

## CI and evidence

CI currently formats, compiles, lints, tests, and builds docs on three operating systems. Keep the reference simulator independent. Record failures and limitations accurately. A passing test suite verifies only the covered behaviors and does not prove the model matches production.

## M2 correctness evidence

Deterministic tiny-model enumeration checks sequential and parallel composition, mixtures, finite repeats, retries with backoff and a deadline, timeouts, and hedges against the analyzer's outward probability bounds. The reference model enumerates raw `(duration, outcome, probability)` atoms and implements outcome precedence and operator rules directly; it does not call analyzer PMF composition, mixing, retry, hedge, or lowering helpers. Unit cases also cover branch weights, shared conditions, retry stopping and exhaustion, timeout boundaries, hedge winners and failures, zero weights, invalid probability mass, nonfinite inputs, unsupported policies, and resource caps. CLI tests distinguish validation, inconclusive missing assumptions, and PASS under explicit independence. CI runs format, check, warnings-denied Clippy, tests, and docs on the configured matrix.

## Current M3 unrestricted-bound evidence

An independent finite enumeration covers every non-empty support of three Bernoulli event bits with uniform atom weights. For each resulting joint distribution, the union probability is checked against the event-marginal Fréchet/union interval. A separate 20-call synthetic fan-out fixture checks the `.5%` lower and `10%` upper headline bounds. Nested/sequential unrestricted inputs are tested to return unsupported rather than an independence result. This does not validate LP optimization or resource-group modeling because neither is implemented yet.
