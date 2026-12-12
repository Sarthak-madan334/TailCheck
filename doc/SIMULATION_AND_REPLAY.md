# Deterministic model replay

## Scope

Use virtual time, deterministic event order (time then stable ID), explicit outcomes and versioned seeded RNG. Artifact records schema, seed, engine/RNG version, IR/contract hashes, workload, assumptions, events and deadline.

## Design

Scenario must be feasible under selected joint model. Shrink only while preserving constraints. One slow execution shows possibility, not percentile risk. Replay is not real application execution.

## Acceptance and status

Keep separate from independent reference simulator; cap events/scenarios/runtime and report incomplete search.


## Purpose and separation

Replay demonstrates one feasible modeled execution. It can show that a slow path is possible under selected distributions, but one replay cannot establish a tail percentile or miss probability. Keep the reference simulator independent from analyzer lowering and probability composition so the comparison can catch shared implementation mistakes.

## Deterministic replay

Use virtual time, stable event ordering, explicit outcomes, and a versioned random generator seed. Record the IR and contract hashes, workload, model choices, engine version, seed, event sequence, and any search limits. A replay should be reproducible from its artifact.

## Validation

Compare analyzer predictions with a separately implemented simulator over held-out topologies, traffic patterns, and load levels. Report sample sizes, uncertainty, failures, incomplete searches, and unsupported scenarios. Replay and simulation are planned capabilities, not part of M1.
