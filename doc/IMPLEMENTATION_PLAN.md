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

Code and fixtures are present. Local formatting, compilation, lint, unit/integration/property, and documentation checks have passed on the available Rust toolchain; hosted CI still needs to pass before release acceptance. See [M1 implementation report](M1_IMPLEMENTATION_REPORT.md) for current evidence.

## M2 implementation

The branch adds finite outcome-PMF composition, outward-rounded probability bounds, separate latency and unsuccessful probabilities, explicit independence, CLI verdicts, and configurable resource caps. Continuing timeout/hedge effects, unknown count laws, and joint branch-condition laws return unsupported. M3 dependence tiers, queueing, Git analysis, and later frontends remain excluded.

## M3 implementation status

M3 includes CLI-selectable shared slowdown states for direct-call root `parallel_all` graphs, explicit conditional independence, state probability ranges, conditional outcome PMFs, and marginal-mixture validation, including dependencies with multiple group factors. Unknown cross-group relationships use conservative event bounds. Unrestricted direct-call graphs use finite joint LPs with outward-rounded dual feasibility/objective enclosures under state/work caps and analytic fallback for larger supports. Other graph shapes remain explicitly unsupported. See [M3 implementation report](M3_IMPLEMENTATION_REPORT.md).
