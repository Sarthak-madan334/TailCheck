# Components and data flow

## Scope

TOML and later restricted Python parse and lower to IR. Contracts supply load-scoped outcome distributions. Git diff maps changes and affected endpoints. Math/verifier compute risk intervals. CLI emits diagnostics, JSON and replay artifacts.

## Design

Boundaries: CLI orchestrates; IR is language-neutral; contracts retain provenance; unsupported nodes propagate; solver/parser failure cannot become PASS. Outputs include hashes and assumptions.

## Acceptance and status

No cyclic crate dependencies. Replay and independent benchmark simulator must not share analyzer lowering, PMF composition or verifier. Cap graph/support/state growth.
