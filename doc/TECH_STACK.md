# Candidate technologies

## Scope

Stable Rust/Cargo; serde, toml, serde_json; custom discrete PMFs; optional petgraph; good_lp/microlp for small LPs; clap, thiserror, tracing; Git CLI first; GitHub Actions.

## Design

M5 parser candidate is Ruff behind an adapter; tree-sitter fallback. Proposal notes Ruff API instability; pin and use golden tests. Syntax parsing does not resolve semantics. Replay may use rand_chacha. Telemetry M6 may use opentelemetry-proto.

## Acceptance and status

Review versions, license, API stability, maintenance, MSRV and supply-chain risk before pinning. No UI/server required for MVP.


## Current choices

The M1 workspace uses stable Rust and Cargo. Serde provides typed serialization, TOML parses the configuration format, Clap defines the CLI, and ordered maps support reproducible output. The workspace is divided into IR, contract, DSL, and CLI crates.

## Deferred choices

Probability solvers, Python parsers, telemetry libraries, Git wrappers, and replay RNGs are not required for M1. Evaluate each when its milestone begins. Compare license, maintenance, API stability, platform support, memory use, and whether a dependency preserves the correctness requirements.

## Toolchain policy

The workspace declares Rust 1.85 as its minimum and CI currently uses stable. Verify that dependencies honor the declared minimum. Pin toolchain and action versions deliberately when reproducible release builds are required.
