# Components and data flow

## Scope

TOML and later restricted Python parse and lower to IR. Contracts supply load-scoped outcome distributions. Git diff maps changes and affected endpoints. Math/verifier compute risk intervals. CLI emits diagnostics, JSON and replay artifacts.

## Design

Boundaries: CLI orchestrates; IR is language-neutral; contracts retain provenance; unsupported nodes propagate; solver/parser failure cannot become PASS. Outputs include hashes and assumptions.

## Acceptance and status

No cyclic crate dependencies. Replay and independent benchmark simulator must not share analyzer lowering, PMF composition or verifier. Cap graph/support/state growth.


## M1 boundary and data flow

The CLI owns file access, output formatting, and exit status. The DSL crate owns parsing, diagnostics, and lowering. Contract types carry load and evidence context. The IR crate stays independent of TOML and CLI concerns. This direction keeps later Python, Git, and analysis components replaceable without changing operation semantics.

## Failure handling

Every parser, reference, resource-limit, and unsupported-operation failure must stop before analysis. A valid IR is only a structurally consistent input. It cannot imply an SLO result. Keep resource caps close to the untrusted input boundary, and preserve deterministic ordering in diagnostics and serialized reports.

## Extension points

Later analysis crates may consume `ValidatedProject` and add probability composition or dependence bounds. They should not reinterpret the TOML schema independently. New node variants must define child traversal, graph validation, load accounting, serialization behavior, and fixture coverage together.
