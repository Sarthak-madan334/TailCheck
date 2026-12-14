# M1 workspace structure

The repository is a Cargo workspace, with dependency flow from the CLI and DSL into domain crates:

| Crate | Current responsibility |
|---|---|
| `tailcheck-ir` | Typed identifiers, source span, operation nodes, edges, graph checks |
| `tailcheck-contracts` | Workload, load-scoped dependency distributions, evidence metadata, slowdown-state contracts, endpoint SLO inputs |
| `tailcheck-analysis` | Independent PMF composition, resource-group direct parallel bounds, and capped unrestricted direct-call LP/event bounds |
| `tailcheck-dsl` | Strict TOML parsing, semantic checks, load estimate, IR lowering |
| `tailcheck-cli` | `init`, `validate`, and `analyze` commands, text/JSON output and exit codes |

Fixtures live in `examples/valid` and `examples/invalid`; unit and integration tests live beside each crate. CI configuration is in `.github/workflows/ci.yml`. Git integration, Python, telemetry, simulation, and repair remain later work.

The M1 report records the original milestone checks. Current analyzer verification is recorded in [M3 implementation report](M3_IMPLEMENTATION_REPORT.md); hosted CI still needs to run on the PR branch.


## Crate responsibilities

`tailcheck-ir` defines IDs, operations, source spans, edges, and graph checks. `tailcheck-contracts` defines workloads, evidence, dependency distributions, slowdown-state contracts and endpoint budgets. `tailcheck-analysis` composes independent PMFs, models conditional shared slowdown within direct-call parallel groups, and solves capped unrestricted direct-call LPs with conservative event fallbacks. `tailcheck-dsl` parses strict TOML and lowers it into those domain types. `tailcheck-cli` connects commands to files and formats diagnostics. Dependencies should flow from CLI and parser toward the domain crates.

## Where work belongs

Keep parser-only syntax in the DSL crate. Put reusable invariants on contract or IR types. Keep command argument parsing and exit behavior in the CLI. Place valid and invalid end-to-end samples in `examples/`, and keep regression tests near the crate whose behavior they protect.

## Planned growth

Analysis, Git comparison, Python parsing, simulation, telemetry, and repair need separate modules or crates when introduced. Do not create empty crates before a milestone needs them. See the M1 report for current implementation and verification status.
