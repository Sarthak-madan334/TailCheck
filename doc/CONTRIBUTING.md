# Contribution expectations

## Scope

Proposal stage; settle license and decisions first. Establish Rust toolchain/MSRV, formatting, Clippy and test commands. PRs explain behavior, assumptions, correctness evidence, security impact and docs.

## Design

Verification changes require correctness argument, exact tiny-model oracle cases, invariants and regression fixtures. Do not use analyzer as its own oracle or turn missing evidence into zero.

## Acceptance and status

Benchmark claims require reproducible held-out data, denominators and uncertainty. Define private security channel before public release.


## Development workflow

Keep changes within the milestone being implemented. Read the relevant design documents before changing an operation or contract field. Update examples, tests, CLI behavior, and documentation in the same change when the public schema changes. Keep unsupported behavior explicit and fail closed.

## Review checklist

A review should check error paths, resource caps, deterministic output, path handling, probability validation, and whether evidence load matches the estimated offered load. For semantic changes, include small hand-checkable fixtures and explain the assumptions. Never describe an estimate as a proof or an M1 validation result as SLO compliance.

## Local checks

Use `cargo fmt --all`, `cargo check --workspace --all-targets`, `cargo clippy --workspace --all-targets`, and `cargo test --workspace`. The repository CI runs these checks across three operating systems. Update this section when the supported toolchain or commands change.

## Updating GitHub Actions

Reference third-party actions by full commit SHA, with a comment naming the reviewed upstream release or ref. To update a pin, choose the intended upstream release, verify its tag or commit in the action's official repository, resolve the tag to its full commit SHA, and review the upstream change before editing the workflow. Keep `permissions` limited to what the workflow needs and disable checkout credential persistence unless a later step needs authenticated Git operations. Run the workflow checks after changing a pin. Do not replace a SHA with a mutable major-version or branch reference.
