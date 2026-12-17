# CLI specification: M1 implementation

`tailcheck --help` and `tailcheck --version` are provided by Clap. Commands:

- `tailcheck init [--path FILE] [--force]`: create a starter TOML file; existing files are preserved unless `--force` is specified.
- `tailcheck validate [--config FILE]`: parse schema v1, validate contracts and operation graph, estimate offered dependency loads, and emit text by default or JSON with global `--format json`.
- `tailcheck probe --url URL [--deadline-ms MS] [--miss-budget RATE] [--requests N] [--concurrency N]`: quickly measure a running HTTP endpoint without a config file. It reports p50/p95, errors, observed deadline misses, and a 95% Wilson interval. Defaults are a 1000 ms deadline, 1% miss budget, 500 requests, and concurrency 10; `curl` must be installed. Concurrency is capped at 16. Exit codes are 0 when the interval is within budget, 1 when it is over budget, 2 when it overlaps the budget, and 3 for invalid options or missing `curl`. Results are screening evidence only, not production SLO evidence, a sustained-load test, or a substitute for dependency modeling. Repeated GET requests must be safe for the selected endpoint.

Exit codes: 0 valid/success; 3 input, validation, or I/O failure; 4 unsupported schema operation. Output sets `analysis_performed=false`; successful text explicitly says validation is not SLO compliance evidence. No SLO pass/fail exit codes exist in M1.


## Command behavior

`init` writes a starter schema to the requested path and refuses to replace an existing file unless `--force` is present. `validate` reads UTF-8 TOML and reports schema, contract, load-range, and graph diagnostics. Both commands support text output and machine-readable JSON. Help and version output come from the command parser.

`analyze --config FILE --assume-independent` runs M2 endpoint composition. Omitting the assumption flag returns an inconclusive result when composition requires a joint model. JSON sets `analysis_performed` to true and reports endpoint bounds, budget, verdict, assumptions, and diagnostics. `validate` remains structural validation and reports `analysis_performed: false`.

## Exit and output contract

Exit code 0 means the file passed structural validation. Code 3 covers invalid input and file errors. Code 4 marks unsupported operation constructs. The JSON result includes `analysis_performed: false`; successful text output also states that no SLO analysis ran. Automation must not interpret validation success as a latency guarantee.

## Future compatibility

Treat JSON keys, diagnostic codes, and exit values as interfaces. Add fields compatibly or version the output schema when meaning changes. Future diff and analysis commands need separate documented exit outcomes for fail, inconclusive, and unsupported results.


## M2 analyze command

`tailcheck analyze --config FILE --assume-independent` evaluates finite operation graphs under an explicit independence assertion covering dependency outcomes, repeat/retry executions, count selection, and branch choices. `--max-support`, `--max-intermediate`, `--max-operations`, and `--max-work` limit analysis resources. JSON sets `analysis_performed: true` and reports each endpoint's `lower`, `upper`, `budget`, `verdict`, latency-miss and unsuccessful-outcome bounds, assumptions, dependency evidence (provenance, sample count, target load and validated load range), and diagnostics. `validate` keeps `analysis_performed: false`.

### M4 revision comparison

`tailcheck diff --repo PATH --base REV --head REV [--merge-base] [--config FILE] [--base-config FILE] [--head-config FILE] [--dependence-tier independent|resource-group|unrestricted] [--format json]` analyzes each revision's committed config blob without checking out or modifying the worktree. JSON schema version 1 reports immutable hashes, changed files, affected endpoints/dependencies, base/head risk bounds, the interval `[head.lower - base.upper, head.upper - base.lower]`, assumptions, diagnostics, and `exit_code`. Added/removed endpoints and incompatible workload/load/SLO/dependence assumptions are surfaced explicitly. Exit precedence is `3 > 1 > 4 > 2 > 0` (invalid, regression, unsupported, inconclusive, success).

The pull-request diagnostic workflow runs on `pull_request` with `contents: read`, pinned actions, no secrets and no write API calls. It passes commit IDs as environment variables and uses Git argument arrays in the CLI. Unsupported/ambiguous comparisons must remain inconclusive; the workflow output is diagnostic evidence, not a merge gate for configurations whose assumptions changed.

PASS requires the outward-rounded upper miss bound to be at most the budget. FAIL requires the lower bound to exceed it. Otherwise the result is INCONCLUSIVE. Input errors are INVALID, unsupported semantics are UNSUPPORTED. Exit codes: 0 successful init/validate or all analyzed endpoints PASS; 1 FAIL; 2 INCONCLUSIVE; 3 invalid input or I/O; 4 unsupported behavior. Aggregate precedence is `3 > 1 > 4 > 2 > 0`.

The separate `probe` command uses an approximate Wilson score interval for the observed HTTP miss fraction. Its `WITHIN_BUDGET_IN_THIS_PROBE` and `OVER_BUDGET_IN_THIS_PROBE` labels are intentionally distinct from model-based `PASS` and `FAIL` results. Samples are concurrent bursts, not a configured sustained request rate; temporal correlation, workload mix, authentication, and dependency attribution are not inferred.

The numerical model encloses each parsed interior probability in its adjacent floating-point values, preserves exact zero and one, and rounds composition interval arithmetic outward. A valid distribution must admit total mass one within those input enclosures; malformed mass is rejected without normalization.

Verdicts are conditional on the supplied dependency distributions applying throughout their declared load ranges. Measured or empirical distributions without explicit statistical confidence bounds widen all endpoint metrics to `[0, 1]`, producing INCONCLUSIVE rather than treating a sample histogram as the true distribution. A workload profile whose request mix is not represented in the operation graph has the same conservative fallback. The result lists these conditions and the dependency evidence used. Unsupported joint behaviors and resource limits also remain inconclusive or unsupported; no approximation is silently treated as exact.

### Current M3 dependence option

`tailcheck analyze --config FILE --dependence-tier unrestricted` supports a root `call`, or a root `sequential`/`parallel_all` whose children are direct calls. Finite joint supports within internal state/work caps use a dual-certified joint LP; larger supports use conservative event-level Fréchet/union bounds. Other shapes return `UNSUPPORTED`; they are never passed through independent convolution.

`tailcheck analyze --config FILE --dependence-tier resource-group` supports a root `parallel_all` of direct calls with slowdown models on every referenced dependency. Resource groups require `states = [{ id, probability_min, probability_max }, ...]` under `[resource_groups.ID]` and `conditional_outcomes = { STATE = [[duration_ms, probability, outcome], ...] }` under every member dependency. The conditional distributions must admit a common state-probability mixture matching the declared marginal. Calls are independent conditional on the shared state; dependence across groups remains unrestricted. Unsupported graph shapes and missing models return `UNSUPPORTED`.

`--dependence-tier independent` is equivalent to the legacy `--assume-independent` option. The two flags conflict. Every result reports its selected `evidence_tier` and assumptions.

## M2 review fixes

The CLI caps configuration input at 1 MiB while reading. The analyzer distinguishes `INVALID` for invalid distribution or missing reference (exit 3), `INCONCLUSIVE` for resource limits or missing independence (exit 2), and `UNSUPPORTED` for unsupported semantics (exit 4). The work cap is cumulative for each endpoint analysis.
