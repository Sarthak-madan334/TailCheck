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

## M2 implementation

The branch adds finite outcome-PMF composition, outward-rounded probability bounds, separate latency and unsuccessful probabilities, explicit independence, CLI verdicts, and configurable resource caps. Continuing timeout/hedge effects, unknown count laws, and joint branch-condition laws return unsupported. M3 dependence tiers, queueing, Git analysis, and later frontends remain excluded.

## M3 implementation status

The current M3 work adds CLI-selectable unrestricted Fréchet/union bounds for a root sequence or parallel-all whose children are direct calls. Sequential bounds use strong per-call miss events and `floor(deadline/n)` union thresholds. It does not yet implement resource-group latent states, tighter Makarov/LP sequential-sum bounds, joint-distribution optimization, or load compatibility checks across changed call multiplicity. See [M3 implementation report](M3_IMPLEMENTATION_REPORT.md); M3 remains in progress.
