# Contribution expectations

## Scope

Proposal stage; settle license and decisions first. Establish Rust toolchain/MSRV, formatting, Clippy and test commands. PRs explain behavior, assumptions, correctness evidence, security impact and docs.

## Design

Verification changes require correctness argument, exact tiny-model oracle cases, invariants and regression fixtures. Do not use analyzer as its own oracle or turn missing evidence into zero.

## Acceptance and status

Benchmark claims require reproducible held-out data, denominators and uncertainty. Define private security channel before public release.


## Development workflow

Keep changes within the milestone being implemented. Read the relevant design documents before changing an operation or contract field. Update examples, tests, CLI behavior, and documentation in the same change when the public schema changes. Keep unsupported behavior explicit and fail closed.

## Rust toolchain

The workspace declares Rust 1.85 as its minimum supported version in the root manifest. CI currently uses the latest stable Rust toolchain. `Cargo.lock` and `--locked` keep dependency resolution fixed; they do not pin the compiler. When reproducing a CI run exactly, use the Rust version reported by that run.

## Dependency updates

Update dependencies intentionally with `cargo update` or a targeted `cargo update -p <package>`, then review and commit the resulting `Cargo.lock` changes with the manifest changes. Run the locked verification commands above after updating. Do not regenerate or modify the lockfile as part of routine checks; CI uses `--locked` and will fail if dependency resolution would change it.

### RustSec advisory checks

Install the same pinned advisory scanner used by CI, then audit the committed lockfile:

```sh
cargo install cargo-audit --version 0.22.2 --locked
cargo audit --file Cargo.lock
```

CI runs this check on every push and pull request. `--file Cargo.lock` makes the audited resolution explicit and prevents the audit command from generating a different lockfile. The check reports vulnerable direct and transitive crates with their advisory IDs and dependency paths. For a finding, inspect the path with `cargo tree -i <crate>@<version>`, update the dependency or its parent where possible, review the lockfile diff, and rerun the audit. Do not merge an unresolved vulnerability without an explicit maintainer decision.

There are no advisory ignores configured. Prefer upgrading over an ignore. If an exception becomes necessary, record the exact RustSec ID, affected dependency path and feature, why it is not currently exploitable or cannot yet be fixed, an owner, and a review/expiry date alongside the ignore. Remove the exception as soon as the dependency is fixed or the review date arrives; never use broad wildcard ignores.

## Review checklist

A review should check error paths, resource caps, deterministic output, path handling, probability validation, and whether evidence load matches the estimated offered load. For semantic changes, include small hand-checkable fixtures and explain the assumptions. Never describe an estimate as a proof or an M1 validation result as SLO compliance.

## Local checks

Use the locked commands below before opening a pull request. `cargo fmt` does not resolve dependencies, so it does not take `--locked`.

```sh
cargo fmt --all -- --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo doc --workspace --no-deps --locked
cargo build --workspace --release --locked
```

CI runs formatting, check, Clippy, tests, and documentation on Linux, Windows, and macOS. It also runs the locked release build on Linux. Update this section when the supported toolchain or CI commands change.

## Updating GitHub Actions

Reference third-party actions by full commit SHA, with a comment naming the reviewed upstream release or ref. To update a pin, choose the intended release or branch ref, verify it in the action's official repository, resolve that ref to its full commit SHA, and review the upstream change before editing the workflow. Keep `permissions` limited to what the workflow needs and disable checkout credential persistence unless a later step needs authenticated Git operations. Run the workflow checks after changing a pin. Do not replace a SHA with a mutable major-version or branch reference.
