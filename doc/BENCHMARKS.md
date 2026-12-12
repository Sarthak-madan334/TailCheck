# Validation methodology; no measured results

## Scope

Independent event simulator models arrivals, FCFS queues, service times, shared slowdowns, retries, bursty fan-out and saturation. Later test controlled FastAPI. Compare fan-out heuristic, independence-only, resource-group and unrestricted tiers.

## Design

Separate training/calibration/held-out by topology, seed, traffic and load. Report precision/recall, FPR/FNR, inconclusive/unsupported, coverage, risk error, bound violations, runtime and memory with denominators/CIs. Abstentions are not correct predictions.

## Acceptance and status

Tail ground truth needs adequate samples/repeated batches. Publish seeds, environment, failures and uncertainty. Never fabricate targets.
