# M1 workspace structure

The repository is a Cargo workspace, with dependency flow from the CLI and DSL into domain crates:

| Crate | M1 responsibility |
|---|---|
| `tailcheck-ir` | Typed identifiers, source span, operation nodes, edges, graph checks |
| `tailcheck-contracts` | Workload, load-scoped dependency distributions, evidence metadata, endpoint SLO inputs |
| `tailcheck-dsl` | Strict TOML parsing, semantic checks, load estimate, IR lowering |
| `tailcheck-cli` | `init` and `validate` commands, text/JSON output and exit codes |

Fixtures live in `examples/valid` and `examples/invalid`; unit and integration tests live beside each crate. CI configuration is in `.github/workflows/ci.yml`. Later analysis, Git integration, Python, telemetry, simulation, and repair crates are intentionally outside M1.

The implementation remains unverified until the Rust CI workflow passes. See [M1 implementation report](M1_IMPLEMENTATION_REPORT.md).


## Crate responsibilities

`tailcheck-ir` defines IDs, operations, source spans, edges, and graph checks. `tailcheck-contracts` defines workloads, evidence, dependency distributions, and endpoint budgets. `tailcheck-dsl` parses strict TOML and lowers it into those domain types. `tailcheck-cli` connects commands to files and formats diagnostics. Dependencies should flow from CLI and parser toward the domain crates.

## Where work belongs

Keep parser-only syntax in the DSL crate. Put reusable invariants on contract or IR types. Keep command argument parsing and exit behavior in the CLI. Place valid and invalid end-to-end samples in `examples/`, and keep regression tests near the crate whose behavior they protect.

## Planned growth

Analysis, Git comparison, Python parsing, simulation, telemetry, and repair need separate modules or crates when introduced. Do not create empty crates before a milestone needs them. See the M1 report for current implementation and verification status.
