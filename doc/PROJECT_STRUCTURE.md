# Incremental Cargo workspace

## Scope

Proposed crates: CLI, IR, DSL, contracts, math, verifier, diff; later Python, replay, telemetry, repair. Add examples, tests, benchmarks and GitHub Actions. Independent ground-truth simulator is isolated.

## Design

Create only necessary crates per milestone. Dependency direction flows downward: verifier uses IR/contracts/math; math never depends on verifier. Unit tests near modules, integration fixtures at workspace level. MSRV remains open.

## Acceptance and status

undefined
