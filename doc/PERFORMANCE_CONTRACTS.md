# Latency and outcome evidence

## Scope

Contracts store workload, traffic class, offered load including background (or utilization and capacity), deployment, resource group, provenance, measurement window, sample count, observed range, uncertainty and expiry. Synthetic inputs are labeled.

## Design

Use discrete duration/outcome PMFs preserving failures, retryable errors, timeouts and cancellation. Match base/head only inside validated workload and load range. New fan-out can invalidate load match; require new evidence or INCONCLUSIVE.

## Acceptance and status

Loop counts are distributions and may depend on shared state. Telemetry samples can be biased; sample count alone does not certify a tail.
