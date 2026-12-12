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

M2 has an initial discrete outcome-PMF composer, CLI analysis command, resource limits, and focused tests. Its supported composition model requires an explicit independence assertion. The branch does not implement M3 dependence tiers or proof-grade arithmetic, and unsupported joint behaviors remain inconclusive/unsupported. M2 verification status is determined by the latest CI run on `m2-probability-composition`; documentation must not describe this as a formal guarantee.


### M2 verification boundary

The branch workflow verifies build, lint, test, and docs on its configured matrix. The analyzer's probability composition is still a non-certified floating-point implementation; endpoint verdicts remain `INCONCLUSIVE` with universal `[0, 1]` bounds. Proof-grade outward-rounded arithmetic and the full independent oracle/property suite are outstanding before M2 can claim PASS/FAIL capability.
