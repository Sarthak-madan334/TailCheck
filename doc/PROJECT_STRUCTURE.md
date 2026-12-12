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
