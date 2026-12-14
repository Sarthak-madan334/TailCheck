# M1 DSL specification (implemented subset)

Input is strict TOML with `schema_version = 1`. Root tables are `[workloads.<id>]`, `[resource_groups.<id>]`, `[dependencies.<id>]`, `[conditions.<id>]`, and `[endpoints.<id>]`. Unknown fields are rejected. IDs are ASCII letters/digits, underscore, dot, or dash, up to 128 characters.

Workloads require positive `load_rps`, `deployment`, and `traffic_class`; optional `background_rps` defaults to zero. Dependencies require their workload, positive `load_rps`, `[dependencies.<id>.load_range]`, `resource_group`, provenance (`synthetic` or `empirical` with source), measurement window/sample count/observed load, and `outcomes` tuples `[duration_ms, probability, outcome]`. Outcome labels are `success`, `retryable_error`, `terminal_error`, `timeout`, or `cancelled`. Probabilities must be in [0,1] and sum to one. Evidence ranges must contain the contract load and the observed range.

Endpoints require workload, positive deadline, max miss probability in [0,1], and one or more `[[endpoints.<id>.operations]]` entries. Operations: `call`, `sequential`, `parallel_all`, `repeat`, `branch`, `mixture`, `retry`, `timeout`, `hedge`. Unknown kinds are rejected as unsupported. `repeat.count` supports fixed, normalized discrete distribution, or bounded unknown. A branch references a named condition. Declare a shared condition once with `[conditions.<name>]` and `probability_yes`; branches may omit their own probability. For compatibility, a branch may still provide `probability_yes` inline, but all branches with that name must agree and the parser stores one graph-level probability. Nested operation fields are strict.

```toml
[conditions.region]
probability_yes = 0.25

[[endpoints.checkout.operations]]
kind = "branch"
condition = "region"
yes = { kind = "call", contract = "local" }
no = { kind = "call", contract = "remote" }
```

The validator applies default 1 MiB input, 128 nesting-level, and 10,000-node limits. It checks a structural offered-load estimate against each dependency's declared load range. Retry and hedge use conservative call multiplicities; branch, mixture, and distribution counts use expected multiplicity. This does not model queueing, correlated arrivals, actual runtime cancellation, latency composition, or SLO risk. See the [M1 report](M1_IMPLEMENTATION_REPORT.md).


## Authoring and validation

Start each file with `schema_version = 1`. Define workloads, resource groups, dependencies, and endpoints as named TOML tables. Every dependency links to one workload and resource group, declares a load interval, records provenance and measurement metadata, and supplies duration/probability/outcome rows whose probabilities sum to one.

Each endpoint contains one or more operation tables. Nested operations express calls, sequential and parallel groups, repeats, branches, mixtures, retries, timeouts, and hedges. IDs use portable ASCII letters, digits, dots, underscores, and dashes. Unknown fields are errors. Unsupported operation kinds receive a distinct diagnostic.

## Limits and load scope

The parser caps input size, nesting, and node count. The validator estimates expected downstream call multiplicity for branch, mixture, and count distributions. Retry and hedge use conservative multiplicities. The resulting offered load must fit the dependency's declared evidence range. This check does not model arrival bursts, queueing, or latency composition.

## Compatibility

Treat field names and enum spellings as public API. Bump the schema version for incompatible changes and retain valid and invalid fixtures for every supported operation.


## M2 analysis interpretation

The analyzer consumes finite joint duration/outcome rows. Every probability distribution (outcomes, request mixes, branch/count/mixture weights) must have total mass one within outward-rounded adjacent-float bounds: interior inputs are enclosed by neighboring representable floats, while exact zero and one remain exact. No absolute epsilon is added, and values are never renormalized. Zero-weight entries contribute no mass and may be omitted from the analyzed support; positive weights are retained. Sequential execution stops on a non-success and skips later operations, parallel-all waits for every child, and repeat integrates every count point. A named branch condition is sampled once and reused wherever referenced. Use `--assume-independent` to assert independent dependency outcomes, repeat/retry executions, and distinct branch conditions. Multiple distinct branch conditions without a joint law, bounded-unknown counts, and continuing timeout/hedge work are unsupported. `validate` remains structural.

## M2 input safeguards

`retryable_outcomes` accepts only `retryable_error`. A floating-point literal that rounds to zero or one without denoting that exact boundary is rejected, including an underflowed positive mass. This conservative rule also applies to other numeric TOML fields because conversion to binary floats occurs during parsing. Use exact `0.0` and `1.0` for boundary probabilities.


## R2 versioned contract context

Root `schema_version = 1` remains compatible with the original load-scoped fields. Root `schema_version = 2` requires a `[workloads.<id>.profile]` table, a `[workloads.<id>.deployment_context]` table, and a `[dependencies.<id>.load_assumptions]` table. Each nested contract currently requires `schema_version = 1`; unknown fields and unsupported nested versions are rejected. See [R2 contract format](R2_CONTRACTS.md) and the valid [R2 example](../examples/valid/r2_contracts.toml).

A version-2 profile may specify a normalized request mix, payload size in bytes, and/or data shape. The request mix defaults to an empty map; at least one of these characteristics must be supplied. Deployment context records environment, runtime, optional region and instance type, optional CPU/memory (which must be supplied together), and an optional SHA-256 configuration fingerprint. Each table carries its own provenance source. Load assumptions use `requests_per_second`, declare target and inclusive evidence range, and must match the dependency's existing load values exactly. Defaults are limited to fields explicitly marked optional; no profile, deployment, or load assumption is synthesized for schema 2.
