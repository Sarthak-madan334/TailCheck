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

M3 now includes CLI-selectable shared slowdown states for direct-call root `parallel_all` graphs, with conditional independence explicit in the resource-group contract, state probability ranges, conditional outcome PMFs, and marginal-mixture validation. Calls from different groups remain dependent and use Fréchet/union bounds. Unrestricted direct-call graphs use a finite joint LP with checked dual certificates under state/work caps and analytic fallback for larger supports; all other graph shapes remain explicitly unsupported. See [M3 implementation report](M3_IMPLEMENTATION_REPORT.md); nested dependence-aware operations and multi-group dependencies still block full M3 readiness.
