# Milestones; no calendar estimates

## Scope

M1 IR/TOML; M2 probability semantics; M3 dependence verifier; M4 Git/CLI/CI initial release; M5 restricted Python/replay; M6 telemetry/load/queue; M7 repair/inverse analysis. M1-M4 are initial release target.

## Design

Gates: M1 schema/oracle started; M2 exact small cases; M3 sound tiers/fallback; M4 synthetic FAIL and independent validation; M5 unsupported fixtures/replay stability; M6 load sweep; M7 repair preconditions.

## Acceptance and status

Independent validation begins M1-M3 and continues through M4.


## Milestone gates

M1 establishes typed operations, contracts, parser behavior, resource limits, and CI. M2 adds probability composition and exact small-model comparisons. M3 adds dependence tiers and robust bounds with conservative fallback. M4 adds Git comparison, usable CI output, and an independently checked demonstration. Each gate requires documented evidence, not just code completion.

M5 explores restricted Python parsing and deterministic replay. M6 studies telemetry ingestion and queue estimates against an independent simulator. M7 evaluates repairs and inverse questions with semantic preconditions. These later stages depend on correct load and outcome semantics from earlier milestones.

## Planning rule

No calendar estimate is implied. A milestone is complete only when its tests, documentation, failure behavior, and independent checks meet the stated acceptance criteria. Unsupported or inconclusive cases must remain visible in every release.

## M2 boundary

M2 composes finite outcome PMFs under explicit independence, including sequence, parallel-all, fixed and probabilistic repeats, branches, mixtures, retries, and cancel-on-timeout or cancel-on-hedge paths. It does not implement correlated resource groups, unrestricted dependence LPs, Git comparison, source parsing, or production calibration. Those remain later milestone work.


## M2 status on the probability-composition branch

M2 provides finite outcome-PMF composition, explicit independent-execution analysis, outward-rounded probability bounds, endpoint verdicts, CLI output, resource caps, and focused oracle tests. M3 adds shared slowdown-state and unrestricted direct-call tiers with LP and conservative fallbacks. Unsupported joint behaviors remain explicit. Release readiness follows independent validation and review.

## M3 status

Implemented for the documented supported shapes. The analyzer has a shared slowdown-state tier for direct-call root `parallel_all`, with explicit conditional independence, state probability ranges, marginal compatibility validation, multi-group dependency factors, and conservative bounds where cross-group relationships are unknown. Small finite unrestricted direct-call models use dual-checked joint LP bounds; oversized joint supports fall back to conservative Fréchet/union bounds. Nested dependent operation graphs remain unsupported and are explicit diagnostics. M3 is ready to hand off to M4 with these limitations documented.
