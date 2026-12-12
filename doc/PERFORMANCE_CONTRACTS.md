# Latency and outcome evidence

## Scope

Contracts store workload, traffic class, offered load including background (or utilization and capacity), deployment, resource group, provenance, measurement window, sample count, observed range, uncertainty and expiry. Synthetic inputs are labeled.

## Design

Use discrete duration/outcome PMFs preserving failures, retryable errors, timeouts and cancellation. Match base/head only inside validated workload and load range. New fan-out can invalidate load match; require new evidence or INCONCLUSIVE.

## Acceptance and status

Loop counts are distributions and may depend on shared state. Telemetry samples can be biased; sample count alone does not certify a tail.


## Evidence fields

A dependency contract ties an outcome-labelled duration distribution to a workload, a reference load, a validated load range, a resource group, a provenance source, and measurement metadata. The observed measurement range must contain the reference load and fit the declared contract range. Empirical contracts require a positive sample count. Synthetic contracts should remain visibly labelled.

## Load changes

A new call, retry, or hedge can change downstream offered load. TailCheck estimates structural multiplicity and checks that the resulting load remains inside the evidence range. If it falls outside that range, the input is rejected as unsupported by the evidence rather than extrapolated silently.

## Evidence quality

Sample count alone does not prove tail accuracy. Window length, traffic representativeness, deployment identity, instrumentation bias, expiry, and uncertainty matter. M1 records several of these fields but does not judge freshness or statistical confidence.


## M2 use of contract distributions

M2 reads finite joint duration/outcome mass. A slow success is a latency miss only beyond the endpoint deadline; a fast unsuccessful result is still an outcome failure. The endpoint miss event is their union. Load matching remains a contract precondition and does not model queues. Numeric bounds use outward rounding over the probability enclosures described in the mathematical model; the result remains conditional on declared evidence and independence.
