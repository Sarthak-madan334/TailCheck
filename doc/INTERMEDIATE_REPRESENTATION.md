# Language-independent execution model

## Scope

Each node has stable ID, optional source span, workload and resource metadata. Operations: Call, Sequential, ParallelAll, Repeat, Branch, Mixture, Retry, Timeout, Hedge and Unknown.

## Design

CountSpec is fixed, finite PMF or bounded unknown. RepeatMode is serial or all-of parallel initially. Weights are normalized and condition on declared state. Outcomes distinguish success, retryable error, terminal error, timeout and cancellation.

## Acceptance and status

Sequence sums until terminal outcome; parallel completion uses max with explicit failure policy; repeats integrate each count, never mean count; retry uses eligible outcomes, attempt cap, backoff and deadline; timeout/hedge record continuing or cancelled work. Reject dangling IDs, cycles, invalid PMFs and missing links.


## Node and edge semantics

Each node carries a stable typed ID, optional source span, and one operation. Edges preserve ordered children and their relation, such as sequence, parallel, branch arm, retry body, timeout body, or hedge side. Calls reference dependency contracts through typed IDs. The graph validator checks roots, child references, edge references, duplicates, and cycles.

## Operation-specific information

Repeats retain fixed, finite-distribution, or bounded-unknown counts and a serial or all-parallel mode. Branches and mixtures retain their probabilities. Retry nodes retain attempt limits, backoff, eligible outcomes, and optional deadline. Timeout and hedge nodes retain their deadline or delay and cancellation policy. Unknown operations preserve an explanation and cannot be treated as ordinary calls.

## Evolution

Adding a variant requires updating serde behavior, child traversal, graph edge construction, load accounting, validation, and fixtures. Do not add analysis assumptions to the language-neutral IR unless every frontend can express them consistently.

## M2 analysis output

M2 retains the same IR and evaluates each endpoint root into an outcome-labelled finite PMF. The CLI reports a lower and upper miss probability, the configured endpoint budget, verdict, and assumptions. Independence must be asserted by the user with `--assume-independent`; a missing assertion is inconclusive. M3 correlation tiers are not inferred from resource-group IDs.


## M2 analysis constraints

Analysis preserves duration and outcome in each PMF row. Sequential composition stops at the first non-success; parallel-all waits for every child and takes the maximum duration. The analysis rejects repeated branch-condition names until a joint condition model exists. It rejects bounded-unknown repeat counts and continuing timeout/hedge work. These limits are analysis rules and do not change the schema's descriptive IR.
