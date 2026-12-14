# M1 implementation report

## Delivered in the workspace

- Four-crate Rust workspace: IR, contracts, DSL parser/lowering, and CLI.
- Typed operation model for calls, sequencing, parallel-all, count-controlled repeats, branches, mixtures, retries, timeouts, hedges, and explicit unknown operations.
- Load-scoped dependency contracts with outcome-labelled latency masses, provenance, measurement metadata, and evidence ranges.
- Strict TOML schema with unknown-field rejection, reference and probability validation, graph checks, structural offered-load range checks, and byte/depth/node limits.
- `tailcheck --help`, `--version`, `init`, and `validate`; init preserves existing files unless forced, with text/JSON output and documented exit codes.
- Valid/invalid TOML fixture sets, unit and integration tests, identifier property tests, and cross-platform CI workflow.
- Updated README and implementation-facing documentation.

## Verification status

**Local checks passed; hosted CI remains outstanding.** The M1 checks were subsequently run from the workspace using the installed WSL Rust toolchain. Current analyzer-wide verification is recorded in [M3 implementation report](M3_IMPLEMENTATION_REPORT.md). The original environment limitation is retained below as historical context only.

CI is configured to run `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and `cargo doc --workspace --no-deps` on Ubuntu, Windows, and macOS. Local success does not replace hosted CI.

## Scope boundary and review notes

M1 validates inputs and structural consistency only. The offered-load calculation follows operation structure: sequential/parallel call multiplicities add; repeat count distributions and branch/mixture arms use expected multiplicities; retry and hedge conservatively account for maximum attempts/both paths. It checks the resulting estimate against the contract's declared load range. This is a conservative schema check, not queueing analysis, distribution composition, p99 calculation, confidence estimation, dependence modeling, or SLO verdict. Runtime cancellation semantics and empirical quality are not inferred.

M1 is complete for its documented scope based on the local checks above. Hosted CI on the active PR remains the final cross-platform release gate.
