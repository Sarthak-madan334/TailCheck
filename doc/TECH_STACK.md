# Candidate technologies

## Scope

Stable Rust/Cargo; serde, toml, serde_json; custom discrete PMFs; optional petgraph; good_lp/microlp for small LPs; clap, thiserror, tracing; Git CLI first; GitHub Actions.

## Design

M5 parser candidate is Ruff behind an adapter; tree-sitter fallback. Proposal notes Ruff API instability; pin and use golden tests. Syntax parsing does not resolve semantics. Replay may use rand_chacha. Telemetry M6 may use opentelemetry-proto.

## Acceptance and status

Review versions, license, API stability, maintenance, MSRV and supply-chain risk before pinning. No UI/server required for MVP.
