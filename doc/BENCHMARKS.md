# Validation methodology; no measured results

## Scope

Independent event simulator models arrivals, FCFS queues, service times, shared slowdowns, retries, bursty fan-out and saturation. Later test controlled FastAPI. Compare fan-out heuristic, independence-only, resource-group and unrestricted tiers.

## Design

Separate training/calibration/held-out by topology, seed, traffic and load. Report precision/recall, FPR/FNR, inconclusive/unsupported, coverage, risk error, bound violations, runtime and memory with denominators/CIs. Abstentions are not correct predictions.

## Acceptance and status

Tail ground truth needs adequate samples/repeated batches. Publish seeds, environment, failures and uncertainty. Never fabricate targets.


## Benchmark protocol

Benchmark only after a defined analyzer exists. Separate parser time, lowering time, graph validation, probability composition, and solver time. Generate cases by node count, graph depth, fan-out, PMF support, branch count, and dependence-state count. Report input sizes, compiler and machine details, warm-up policy, repetitions, medians, tail measurements, and peak memory.

## Correctness alongside speed

Every performance case should have a known semantic answer or an independent reference result. Include adversarial inputs near configured limits and report rejected cases separately. A faster result that changes outcomes, drops probability mass, or silently skips unsupported nodes is incorrect.

## Current evidence

M1 has no published benchmark numbers. The benchmark document defines a future measurement plan and makes no performance claim.
