# Deterministic model replay

## Scope

Use virtual time, deterministic event order (time then stable ID), explicit outcomes and versioned seeded RNG. Artifact records schema, seed, engine/RNG version, IR/contract hashes, workload, assumptions, events and deadline.

## Design

Scenario must be feasible under selected joint model. Shrink only while preserving constraints. One slow execution shows possibility, not percentile risk. Replay is not real application execution.

## Acceptance and status

Keep separate from independent reference simulator; cap events/scenarios/runtime and report incomplete search.
