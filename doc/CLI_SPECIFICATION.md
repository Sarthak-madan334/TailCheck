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
