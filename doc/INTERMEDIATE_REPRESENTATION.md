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

M2 evaluates an endpoint root into a finite outcome-labelled PMF with outward-rounded mass intervals. Sequential stops after non-success; parallel-all waits for all children. The CLI reports lower/upper deadline-miss bounds, budget, verdict, distinct latency/outcome bounds, assumptions, and diagnostics. Explicit independence is required. Multiple branch conditions without a joint law, unknown count distributions, and continuing timeout/hedge work are unsupported.
