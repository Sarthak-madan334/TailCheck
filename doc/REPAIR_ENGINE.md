# M7 candidate evaluation

## Scope

Evaluate batching, caching, bounded concurrency, retry caps, timeouts, delayed hedging and dependency budgets. Recompute outcomes, downstream load and contracts for each candidate. Inverse analysis identifies feasible budgets and valuable measurements.

## Design

Batching needs equivalence/order; caching needs invalidation; concurrency needs capacity; retries/hedges need idempotency/cancellation. Without preconditions, recommend measurement only.

## Acceptance and status

No automatic patch unless semantic and side-effect safety are established.


## Candidate evaluation

A repair suggestion should describe the code or contract change, the behavior it assumes, the expected effect on endpoint latency and dependency load, and the evidence needed to evaluate it. Examples include batching, caching, bounded concurrency, retry caps, timeout changes, and delayed hedging. Each can introduce semantic or side-effect changes.

## Safety conditions

Require idempotency before changing retries or hedges. Require invalidation rules before caching. Require ordering and equivalence before batching. Require capacity evidence before raising concurrency. If preconditions cannot be verified, recommend measurement or a human review instead of emitting an automatic patch.

## Verification

Re-run analysis for every candidate, compare base and proposed behavior, and preserve the assumptions in the report. M1 has no repair engine. This document defines later design constraints rather than current command behavior.
