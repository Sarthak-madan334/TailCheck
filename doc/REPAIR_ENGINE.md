# M7 candidate evaluation

## Scope

Evaluate batching, caching, bounded concurrency, retry caps, timeouts, delayed hedging and dependency budgets. Recompute outcomes, downstream load and contracts for each candidate. Inverse analysis identifies feasible budgets and valuable measurements.

## Design

Batching needs equivalence/order; caching needs invalidation; concurrency needs capacity; retries/hedges need idempotency/cancellation. Without preconditions, recommend measurement only.

## Acceptance and status

No automatic patch unless semantic and side-effect safety are established.
