# Conditional evidence limits

## Scope

Results depend on workload, load, deployment, contract accuracy, outcome definitions and dependence assumptions. Traces can be biased; unrestricted bounds can be wide; replay is model-only; queue assumptions limit tail claims.

## Design

Initial Python is narrow; dynamic dispatch, broad framework injection, callbacks and unbounded loops unsupported. Finite LP grows exponentially. Numerical proof/solver assurance not implemented. Git matching can be ambiguous.

## Acceptance and status

Stale contracts can cause false confidence; conservative bounds can over-warn. Every report states assumptions and unsupported reasons.


## What M1 establishes

M1 checks configuration structure, IDs, references, probability totals, selected metadata invariants, parser limits, graph integrity, and whether an estimated offered load falls in a declared evidence range. The calculation uses operation structure and does not establish that real traffic follows that estimate.

## What remains unknown

The implementation does not compose latency distributions, calculate deadline-miss probability, prove an SLO, estimate statistical confidence, infer dependence, model queues, parse application code, compare Git revisions, or repair code. Synthetic evidence is not production evidence. Correct input can still encode inaccurate assumptions or stale measurements.

## Reporting rule

Every later result must state workload, load range, deployment, provenance, dependence tier, unsupported constructs, and any numerical or solver limits. An interval that straddles the budget is inconclusive. Absence of evidence must never become zero risk.

## M2 limits

M2 composes finite supports only under an explicit independence assumption. Bounded unknown repeat counts and operations whose continuing work affects unmodeled downstream load are unsupported. Floating-point bounds use a conservative summation allowance and are not formal proof certificates. M3 is required for correlated dependence bounds and stronger numerical assurance.


## M2 analysis limits

M2 currently composes discrete finite supports only under the explicit `--assume-independent` option. Bounded-unknown repeat counts, repeated shared branch-condition names, timeout work that continues after the deadline, and hedges whose losing work continues are unsupported. The CLI exposes support, intermediate-size, operation, and work caps. The current floating-point allowance is not a formally verified outward-rounding implementation; near-budget cases should be treated as inconclusive, and these results are not proof certificates. No queueing, runtime cancellation side effects, or statistical confidence intervals are calculated.


## Verdict limitation

Although the analyzer composes outcome-labelled finite PMFs, its current floating-point error allowance is not a proof-grade enclosure. Endpoint evaluation therefore reports `[0, 1]` and `INCONCLUSIVE` for supported operations. PASS/FAIL are not currently available from M2. This deliberately preserves sound reporting until certified arithmetic is implemented and independently tested.
