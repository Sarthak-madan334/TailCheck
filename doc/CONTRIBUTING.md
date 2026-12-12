# Contribution expectations

## Scope

Proposal stage; settle license and decisions first. Establish Rust toolchain/MSRV, formatting, Clippy and test commands. PRs explain behavior, assumptions, correctness evidence, security impact and docs.

## Design

Verification changes require correctness argument, exact tiny-model oracle cases, invariants and regression fixtures. Do not use analyzer as its own oracle or turn missing evidence into zero.

## Acceptance and status

Benchmark claims require reproducible held-out data, denominators and uncertainty. Define private security channel before public release.
