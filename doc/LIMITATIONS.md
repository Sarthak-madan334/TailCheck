# Conditional evidence limits

## Scope

Results depend on workload, load, deployment, contract accuracy, outcome definitions and dependence assumptions. Traces can be biased; unrestricted bounds can be wide; replay is model-only; queue assumptions limit tail claims.

## Design

Initial Python is narrow; dynamic dispatch, broad framework injection, callbacks and unbounded loops unsupported. Finite LP grows exponentially and uses hard state/work caps. The solver is not trusted as the bound: TailCheck checks dual feasibility and encloses certificate arithmetic with outward rounding. This validates arithmetic over binary floating-point inputs, not whether supplied contracts match production. Git matching can be ambiguous.

## Acceptance and status

Stale contracts can cause false confidence; conservative bounds can over-warn. Every report states assumptions and unsupported reasons.


## What M1 establishes

M1 checks configuration structure, IDs, references, probability totals, selected metadata invariants, parser limits, graph integrity, and whether an estimated offered load falls in a declared evidence range. The calculation uses operation structure and does not establish that real traffic follows that estimate.

## What remains unknown

The implementation does not compose latency distributions, calculate deadline-miss probability, prove an SLO, estimate statistical confidence, infer dependence, model queues, parse application code, compare Git revisions, or repair code. Synthetic evidence is not production evidence. Correct input can still encode inaccurate assumptions or stale measurements.

## Reporting rule

Every later result must state workload, load range, deployment, provenance, dependence tier, unsupported constructs, and any numerical or solver limits. An interval that straddles the budget is inconclusive. Absence of evidence must never become zero risk.

## M2 limits

M2 composes finite supports under the explicit independent-execution assumption. Bounded unknown repeat counts, multiple branch conditions without a joint law, and continuing timeout or hedge work are unsupported. The CLI caps support, intermediate size, operation visits, and work. Outward-rounded numerical bounds enclose the parsed probability values under standard correctly rounded binary floating-point arithmetic; they do not account for errors or drift in the source evidence itself. No queueing, statistical confidence, production cancellation side effects, or correlated dependence tier is calculated.

## Current M3 limits

Unrestricted analysis handles a root direct call or a root sequence/parallel-all of direct calls. Small finite supports use a capped joint LP with checked dual certificates; larger supports fall back to sound marginal Fréchet/union bounds, which may be wide. Nested unrestricted graphs remain unsupported and are reported explicitly. The resource-group tier handles root `parallel_all` direct calls and supports up to four state factors for a dependency; dependencies spanning multiple groups use conservative event risk extrema before Fréchet/union composition. Cross-group dependence remains unknown. The M2 independence tier remains separate and must be selected explicitly.
