# M1 implementation plan

## Included

1. Define typed IR for calls, sequential and parallel groups, repeats, branches, mixtures, retry, timeout, hedge, and explicit unknown operations.
2. Define load-scoped workload/dependency contracts and outcome-labelled distributions.
3. Parse strict schema-version-1 TOML, reject unknown fields and unsupported operations, validate references and probability sums, and enforce byte/depth/node limits.
4. Estimate structural dependency call multiplicity and check the declared offered-load evidence range. The estimate is conservative for retry/hedge and uses expected branch/mixture/count weights; it is not a queueing model or latency-risk result.
5. Provide `init` and `validate` commands, fixtures, tests, and CI.

## Excluded

No latency composition, robust probability bounds, SLO verdict, Git diff, statistical confidence calculation, runtime instrumentation, simulation, telemetry, repair, or Python frontend.

## Acceptance state

Code and fixtures are present, but M1 is not accepted until formatting, compilation, lint, unit/integration/property tests, docs, and CI pass on a Rust 1.85+ toolchain. Current toolchain limitation and checks not run are recorded in [M1 implementation report](M1_IMPLEMENTATION_REPORT.md).

## M2 scope

M2 adds a finite outcome-PMF analysis crate, an explicit independent-execution assumption, operation composition, endpoint bounds, CLI analysis output, an independent small-model oracle, resource caps, and operation-specific tests. M3 dependence bounds and LP solving remain excluded. Do not mark M2 accepted until CI passes and the oracle covers every operation claimed as supported.


## M2 delivered subset

The branch adds a finite-PMF analyzer, an explicit independence option, endpoint miss bounds, separate latency and unsuccessful probabilities, common operation composition, CLI JSON/text output, and configurable caps. Continuing timeout/hedge effects, shared branch-condition joint laws, unknown count laws, dependence tiers, and proof-grade arithmetic remain unsupported or later work. See the M2 limitation notes; do not mark formal SLO verification as implemented.
