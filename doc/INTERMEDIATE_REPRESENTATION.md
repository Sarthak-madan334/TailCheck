# Language-independent execution model

## Scope

Each node has a stable ID, optional source span, workload and resource metadata. Operations: Call, Sequential, ParallelAll, Repeat, Branch, Mixture, Retry, Timeout, Hedge and Unknown.

## Design

CountSpec is fixed, finite PMF or bounded unknown. RepeatMode is serial or all-of parallel initially. Weights are normalized and condition on declared state. Outcomes distinguish success, retryable error, terminal error, timeout and cancellation.

## Acceptance and status

Sequence processes its ordered child list from first to last and stops after a non-success outcome. Later children are skipped and do not change that occurrence's outcome. Repeated source operations lower to distinct node IDs, and each call occurrence has its own dependency-use record. Parallel completion uses max with explicit failure policy; repeats integrate each count, never mean count; retry uses eligible outcomes, attempt cap, backoff and deadline; timeout/hedge record continuing or cancelled work.


## Node and edge semantics

Each node carries a stable typed ID, optional source span, and one operation. Sequential children are an ordered vector; each corresponding edge carries the same ordinal. Validation rejects mismatched child/edge order, dangling references, duplicate edges, and cycles. Repeated operations remain distinct child occurrences with separate node IDs and dependency-use records, even when they call the same contract. Serialization retains child order, edge ordinals, and each occurrence's contract link.

## Operation-specific information

Repeats retain fixed, finite-distribution, or bounded-unknown counts and a serial or all-parallel mode. Branches reference a named condition; the graph stores that condition's probability once. Every branch referencing the same condition uses the same decision throughout an execution. A reused condition with conflicting probabilities or an undeclared condition is invalid. Analysis evaluates a shared condition once across the sequence; distinct conditions remain unsupported without a joint law. Mixtures retain arm probabilities. Retry nodes retain attempt limits, backoff, eligible outcomes, and optional deadline. Timeout and hedge nodes retain their deadline or delay and cancellation policy. Unknown operations preserve an explanation and cannot be treated as ordinary calls.

## Evolution

Adding a variant requires updating serde behavior, child traversal, graph edge construction, load accounting, validation, and fixtures. Do not add analysis assumptions to the language-neutral IR unless every frontend can express them consistently.

## M2 analysis output

M2 evaluates an endpoint root into a finite outcome-labelled PMF with outward-rounded mass intervals. Sequential stops after non-success; parallel-all waits for all children. The CLI reports lower/upper deadline-miss bounds, budget, verdict, distinct latency/outcome bounds, assumptions, and diagnostics. Explicit independence is required. Multiple distinct branch conditions without a joint law, unknown count distributions, and continuing timeout/hedge work are unsupported.
