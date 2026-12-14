# M4 revision analysis implementation report

## Delivered on `feat/m4-git-regression`

- Added `tailcheck diff` with immutable commit resolution, optional merge-base comparison, per-revision config paths, committed-blob parsing, changed-file/rename reporting, and versioned JSON/text reports.
- Added endpoint semantic fingerprints that ignore source spans and generated node IDs, report affected dependency IDs and endpoint-relative operation paths, and classify new/removed endpoints.
- Added differential risk intervals with outward-rounded subtraction, compatible-assumption checks, load diagnostics, unsupported/inconclusive handling, and the required aggregate exit precedence.
- Preserved M3 conservatism for measured/empirical distributions and unmodeled workload profiles by widening risk bounds to `[0, 1]`.
- Added bounded, fixed-argument Git subprocess execution with isolated environment, disabled prompts/global config, output caps, timeout, safe relative config paths, and no checkout/worktree writes.
- Added a read-only `pull_request` GitHub Actions diagnostic workflow using pinned actions, the passing `single_dependency.toml` sample, and event SHAs passed through environment variables.
- Documented command behavior and current limitations in `CLI_SPECIFICATION.md` and `GIT_DIFF_ANALYSIS.md`.

## Maintainer review

Git input is treated as untrusted. Revision values are arguments to `rev-parse` with option parsing ended, then replaced with validated commit hashes. Git output and config reads are bounded. The workflow has `contents: read`, does not use `pull_request_target`, secrets, or write APIs. Analysis uncertainty remains conservative when evidence assumptions are unsupported.

Operation paths identify endpoint-relative structural slots, not source-line mappings. The workflow emits JSON in its job log and does not post PR comments. Dirty worktree content is deliberately excluded because analysis reads committed objects only. These limits are documented and do not silently change the analysis verdict.

## Verification

- `cargo fmt --all -- --check`: passed.
- `cargo check --workspace --all-targets --locked`: passed with the installed Windows GNU toolchain.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: passed.
- `cargo doc --workspace --no-deps --locked`: passed.
- `cargo test --workspace --locked`: could not link in this environment. The installed Windows MSVC toolchain resolves `link.exe` to the incompatible MSYS utility, and the Windows GNU toolchain's `dlltool` cannot create its required import libraries. Test targets type-check, but runtime tests still need CI or a supported linker.

## Readiness

The feature is implemented locally, but M4 is not marked verified-ready until the full workspace tests run on a supported linker and the GitHub Actions workflow passes on an actual pull request. This branch has not been pushed and no M4 pull request has been opened.
