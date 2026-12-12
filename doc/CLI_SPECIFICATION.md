# CLI specification: M1 implementation

`tailcheck --help` and `tailcheck --version` are provided by Clap. Commands:

- `tailcheck init [--path FILE] [--force]`: create a starter TOML file; existing files are preserved unless `--force` is specified.
- `tailcheck validate [--config FILE]`: parse schema v1, validate contracts and operation graph, estimate offered dependency loads, and emit text by default or JSON with global `--format json`.

Exit codes: 0 valid/success; 3 input, validation, or I/O failure; 4 unsupported schema operation. Output sets `analysis_performed=false`; successful text explicitly says validation is not SLO compliance evidence. No SLO pass/fail exit codes exist in M1.
