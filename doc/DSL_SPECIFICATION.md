# M1 DSL specification (implemented subset)

Input is strict TOML with `schema_version = 1`. Root tables are `[workloads.<id>]`, `[resource_groups.<id>]`, `[dependencies.<id>]`, and `[endpoints.<id>]`. Unknown fields are rejected. IDs are ASCII letters/digits, underscore, dot, or dash, up to 128 characters.

Workloads require positive `load_rps`, `deployment`, and `traffic_class`; optional `background_rps` defaults to zero. Dependencies require their workload, positive `load_rps`, `[dependencies.<id>.load_range]`, `resource_group`, provenance (`synthetic` or `empirical` with source), measurement window/sample count/observed load, and `outcomes` tuples `[duration_ms, probability, outcome]`. Outcome labels are `success`, `retryable_error`, `terminal_error`, `timeout`, or `cancelled`. Probabilities must be in [0,1] and sum to one. Evidence ranges must contain the contract load and the observed range.

Endpoints require workload, positive deadline, max miss probability in [0,1], and one or more `[[endpoints.<id>.operations]]` entries. Operations: `call`, `sequential`, `parallel_all`, `repeat`, `branch`, `mixture`, `retry`, `timeout`, `hedge`. Unknown kinds are rejected as unsupported. `repeat.count` supports fixed, normalized discrete distribution, or bounded unknown. Branch/mixture probabilities are validated. Nested operation fields are strict.

The validator applies default 1 MiB input, 128 nesting-level, and 10,000-node limits. It checks a structural offered-load estimate against each dependency's declared load range. Retry and hedge use conservative call multiplicities; branch, mixture, and distribution counts use expected multiplicity. This does not model queueing, correlated arrivals, actual runtime cancellation, latency composition, or SLO risk. See the [M1 report](M1_IMPLEMENTATION_REPORT.md).


## Authoring and validation

Start each file with `schema_version = 1`. Define workloads, resource groups, dependencies, and endpoints as named TOML tables. Every dependency links to one workload and resource group, declares a load interval, records provenance and measurement metadata, and supplies duration/probability/outcome rows whose probabilities sum to one.

Each endpoint contains one or more operation tables. Nested operations express calls, sequential and parallel groups, repeats, branches, mixtures, retries, timeouts, and hedges. IDs use portable ASCII letters, digits, dots, underscores, and dashes. Unknown fields are errors. Unsupported operation kinds receive a distinct diagnostic.

## Limits and load scope

The parser caps input size, nesting, and node count. The validator estimates expected downstream call multiplicity for branch, mixture, and count distributions. Retry and hedge use conservative multiplicities. The resulting offered load must fit the dependency's declared evidence range. This check does not model arrival bursts, queueing, or latency composition.

## Compatibility

Treat field names and enum spellings as public API. Bump the schema version for incompatible changes and retain valid and invalid fixtures for every supported operation.


## M2 analysis interpretation

The analyzer consumes finite joint duration/outcome rows. Its numerical interpretation encloses each interior probability between adjacent representable binary floats, keeps zero and one exact, and requires normalized mass to be possible within those enclosures. Sequential execution stops on a non-success, parallel-all waits for every child, and repeat integrates every count point. Retry, timeout, and hedge follow the mathematical model. Use `--assume-independent` to assert independent dependency outcomes, repeat/retry executions, count selection, and branch choices. Bounded-unknown counts, multiple branch conditions without a joint law, and continuing timeout/hedge work are unsupported. `validate` remains structural.

## M2 input safeguards

`retryable_outcomes` accepts only `retryable_error`. A floating-point literal that rounds to zero or one without denoting that exact boundary is rejected, including an underflowed positive mass. This conservative rule also applies to other numeric TOML fields because conversion to binary floats occurs during parsing. Use exact `0.0` and `1.0` for boundary probabilities.
