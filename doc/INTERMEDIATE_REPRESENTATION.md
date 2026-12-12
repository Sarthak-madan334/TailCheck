# Language-independent execution model

## Scope

Each node has stable ID, optional source span, workload and resource metadata. Operations: Call, Sequential, ParallelAll, Repeat, Branch, Mixture, Retry, Timeout, Hedge and Unknown.

## Design

CountSpec is fixed, finite PMF or bounded unknown. RepeatMode is serial or all-of parallel initially. Weights are normalized and condition on declared state. Outcomes distinguish success, retryable error, terminal error, timeout and cancellation.

## Acceptance and status

Sequence sums until terminal outcome; parallel completion uses max with explicit failure policy; repeats integrate each count, never mean count; retry uses eligible outcomes, attempt cap, backoff and deadline; timeout/hedge record continuing or cancelled work. Reject dangling IDs, cycles, invalid PMFs and missing links.
