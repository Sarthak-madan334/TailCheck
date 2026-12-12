# CLI specification: M1 implementation

`tailcheck --help` and `tailcheck --version` are provided by Clap. Commands:

- `tailcheck init [--path FILE] [--force]`: create a starter TOML file; existing files are preserved unless `--force` is specified.
- `tailcheck validate [--config FILE]`: parse schema v1, validate contracts and operation graph, estimate offered dependency loads, and emit text by default or JSON with global `--format json`.

Exit codes: 0 valid/success; 3 input, validation, or I/O failure; 4 unsupported schema operation. Output sets `analysis_performed=false`; successful text explicitly says validation is not SLO compliance evidence. No SLO pass/fail exit codes exist in M1.


## Command behavior

`init` writes a starter schema to the requested path and refuses to replace an existing file unless `--force` is present. `validate` reads UTF-8 TOML and reports schema, contract, load-range, and graph diagnostics. Both commands support text output and machine-readable JSON. Help and version output come from the command parser.

`analyze --config FILE --assume-independent` runs M2 endpoint composition. Omitting the assumption flag returns an inconclusive result when composition requires a joint model. JSON sets `analysis_performed` to true and reports endpoint bounds, budget, verdict, assumptions, and diagnostics. `validate` remains structural validation and reports `analysis_performed: false`.

## Exit and output contract

Exit code 0 means the file passed structural validation. Code 3 covers invalid input and file errors. Code 4 marks unsupported operation constructs. The JSON result includes `analysis_performed: false`; successful text output also states that no SLO analysis ran. Automation must not interpret validation success as a latency guarantee.

## Future compatibility

Treat JSON keys, diagnostic codes, and exit values as interfaces. Add fields compatibly or version the output schema when meaning changes. Future diff and analysis commands need separate documented exit outcomes for fail, inconclusive, and unsupported results.


## M2 analyze command

Run `tailcheck analyze --config tailcheck.toml --assume-independent` to opt into the current independent execution model. Without that flag, results requiring joint composition are `INCONCLUSIVE`. Analysis limits can be set with `--max-support`, `--max-intermediate`, `--max-operations`, and `--max-work`; reaching a limit produces an inconclusive diagnostic. JSON output sets `analysis_performed: true` and includes per endpoint `lower`, `upper`, `budget`, `verdict`, `latency_miss_lower/upper`, `unsuccessful_lower/upper`, `assumptions`, and `diagnostics`. Bounds are numerical engineering intervals, not formal proof certificates; this limitation forbids interpreting them as verified guarantees. Exit codes: 0 all endpoints pass or validation succeeded; 1 at least one endpoint fails; 2 inconclusive analysis; 3 invalid input/configuration or I/O; 4 unsupported model semantics. Validation always leaves `analysis_performed: false`.


## Numeric verdict safety correction

Because the current floating-point composer does not provide a certified error enclosure, the CLI reports the safe universal interval `[0, 1]` for miss probability and returns `INCONCLUSIVE` for supported analyses. Estimated PMF calculations are not used as guaranteed bounds. PASS and FAIL remain reserved until proof-grade arithmetic establishes sound upper/lower bounds. Therefore exit code 1 is reserved and is not currently produced by a supported endpoint analysis.
