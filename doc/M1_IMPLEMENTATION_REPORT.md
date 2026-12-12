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

**Not verified.** This environment does not contain `cargo`, `rustc`, `rustfmt`, or `rust-analyzer`. Therefore build, formatting, Clippy, unit, integration, property, fixture, and documentation checks have not run. The code should be treated as a draft until CI is executed and any failures are repaired. No claim of passing tests or compilation is made.

CI is configured to run `cargo fmt --all -- --check`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, and `cargo doc --workspace --no-deps` on Ubuntu, Windows, and macOS.

## Scope boundary and review notes

M1 validates inputs and structural consistency only. The offered-load calculation follows operation structure: sequential/parallel call multiplicities add; repeat count distributions and branch/mixture arms use expected multiplicities; retry and hedge conservatively account for maximum attempts/both paths. It checks the resulting estimate against the contract's declared load range. This is a conservative schema check, not queueing analysis, distribution composition, p99 calculation, confidence estimation, dependence modeling, or SLO verdict. Runtime cancellation semantics and empirical quality are not inferred.

No changes have been pushed. M1 should not be considered complete until the listed CI checks pass.
