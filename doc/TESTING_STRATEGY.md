# M1 testing strategy

M1 includes unit tests for identifiers and graph cycles, probability normalization, DSL lowering and strict schema behavior, and CLI initialization. Integration fixtures cover the supported operation patterns and invalid configurations. Property tests exercise identifier serialization and path-like identifier rejection. CI runs format, compile, lint, test, and documentation checks across three operating systems.

These tests are authored but have not run in the current environment because the Rust toolchain is missing. Their presence is not evidence of passing results. The required verification procedure is recorded in [M1 implementation report](M1_IMPLEMENTATION_REPORT.md).


## M1 checks

Unit tests cover ID validation, graph cycles, contract probability totals, parser limits, strict fields, operation lowering, and CLI file behavior. Integration fixtures cover every supported operation pattern and representative invalid inputs. Property tests exercise identifier encoding and rejection of path-like IDs.

## Later correctness tests

Probability analysis needs exact tiny-model oracles, edge cases at zero and one, and mass-preservation checks. Dependence bounds need exhaustive small joint distributions and tests that exact risk remains inside the reported interval. Git and parser tests need hostile paths, ambiguous matches, unsupported syntax, and resource exhaustion.

## CI and evidence

CI currently formats, compiles, lints, tests, and builds docs on three operating systems. Keep the reference simulator independent. Record failures and limitations accurately. A passing test suite verifies only the covered behaviors and does not prove the model matches production.

## M2 oracle cases

The analyzer suite compares tiny distributions against direct Cartesian-product enumeration implemented separately from the PMF composer. Include sequence duration sums, parallel maxima, terminal outcomes, retry stopping rules, timeout boundaries, and count mixtures. Every exact reference risk must lie inside the reported interval. Property tests should use bounded support and reproducible proptest seeds.


## M2 tests and evidence

The analysis crate has a direct tiny-model enumerator for a two-call sequence and unit tests for sequence/parallel outcomes, deadline equality, finite repeat mixtures, retry stopping, hedge selection, malformed total mass, support/work caps, and explicit independence. CLI tests cover validation versus analysis output and the missing-independence inconclusive status. The reference enumeration is intentionally separate from the composer, but coverage is not yet exhaustive for every operation/outcome combination or property-generated models. Do not describe this suite as full independent oracle coverage until such tests land. CI evidence is recorded by the branch workflow.
