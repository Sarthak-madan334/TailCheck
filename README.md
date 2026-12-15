# TailCheck

**Catch modeled latency regressions before they reach production.**

TailCheck is a local Rust tool for validating load-scoped performance contracts and analyzing supported operation graphs. It provides conditional SLO verdicts for explicitly independent execution, a shared resource-group slowdown model for direct-call fan-out, and unrestricted bounds for direct-call sequences and fan-out.

**Status:** M1-M4 are implemented for the documented support. M3 provides capped finite joint-LP bounds for direct-call graphs, conservative Fréchet fallbacks for larger graphs, and shared slowdown-state analysis for root `parallel_all` graphs, including dependencies affected by multiple resource groups. M4 compares immutable Git revisions and reports modeled endpoint risk changes; unsupported nested dependence shapes return explicit diagnostics. Results are conditional on supplied contract evidence and the selected analysis tier.

## Why

Functional tests can pass while changes add fan-out, serial calls, retries or a slow critical path. Latency depends on measured distributions, load and dependence. Source alone cannot provide those. Missing/out-of-range evidence must not be treated as zero.

## Example

The example in [demo](doc/DEMO.md) illustrates a proposed conditional risk calculation. It is a design fixture, not a result from the current analyzer.

## Implemented capabilities

- Versioned TOML DSL and execution IR (M1-M2).
- Outcome-aware analysis with independent, resource-group and unrestricted dependence tiers.
- Git diff, blast radius, JSON and CI exit codes.

## Later milestones

- Restricted Python/replay (M5), telemetry/queue estimates (M6), and repair evaluation (M7).

The CLI implements `init`, `validate`, `analyze`, a no-config endpoint probe, and Git revision comparison. For a quick first check against a running HTTP service, run `tailcheck probe --url http://localhost:3000/api/healthz`. It measures end-to-end latency and HTTP errors without requiring a TOML file. The defaults use a 1-second deadline and 1% miss budget; adjust them to match your SLO when you know it. This short screening run can catch a slow or failing endpoint, but it is not a representative load test or a dependency model. For contract analysis, select `--dependence-tier independent` only when independence is justified; use `--dependence-tier resource-group` for a root `parallel_all` whose dependencies declare shared slowdown states and conditional outcomes; use `--dependence-tier unrestricted` for a root sequence or `parallel_all` of direct calls. Small finite joint supports use a capped LP with checked dual bounds; larger supports use conservative Fréchet/union bounds. The legacy `--assume-independent` flag remains supported. Unsupported dependence shapes return an explicit diagnostic. Git comparison analyzes versioned configuration snapshots and never executes target-repository code.

## Install

TailCheck is distributed as a standalone binary on GitHub Releases. Release archives include the executable, this README, the MIT license text, and a SHA-256 checksum. Verify the checksum before installing a downloaded binary. The current release targets x64 Linux, x64 Windows, and the architecture provided by GitHub's `macos-latest` runner. On Linux or macOS, verify an archive with `shasum -a 256 -c <archive>.sha256`; on Windows, compare the listed digest with `(Get-FileHash <archive> -Algorithm SHA256).Hash`. For a source build, use Rust 1.85 or newer and run `cargo install --path crates/tailcheck-cli --locked` from a checkout.

## Architecture

~~~mermaid
flowchart LR
  DSL["TOML / later Python"] --> IR["Validated IR"]
  Git["Revisions"] --> Diff["Diff and impact"]
  Contracts["Load-scoped evidence"] --> Verify["Distribution and dependence verifier"]
  IR --> Verify
  Diff --> Report["CLI and JSON"]
  Verify --> Report
~~~

Rust/Cargo, serde/TOML, discrete PMFs, and the pure-Rust `microlp` solver underpin the current implementation. M1-M4 are the initial release target; independent validation starts in M1-M3 and continues through M4. See [roadmap](doc/ROADMAP.md) and [doc/INDEX.md](doc/INDEX.md).

Results depend on supported behavior, valid distributions, matched load and dependence assumptions. Replay does not prove a percentile breach; M/G/1 mean wait is not p99. See [limitations](doc/LIMITATIONS.md). Related-work leads require primary-source verification; no first-of-kind claim is made. See [prior art](doc/PRIOR_ART.md) and [contributing](doc/CONTRIBUTING.md).

## Current implementation status

The analyzer preserves outcomes and applies configurable resource limits. Independent analysis uses outward-rounded probability bounds. Unrestricted analysis supports a call or a root sequence/`parallel_all` of direct calls, using checked finite joint LPs when within limits and conservative Fréchet/union bounds otherwise. Resource-group analysis supports direct-call root `parallel_all` graphs, conditional distributions over up to four resource-group factors per dependency, and conservative event bounds when dependencies span multiple groups. M4 compares Git revisions for the supported configuration snapshots and emits endpoint regression classifications. Other dependent nested graphs are explicitly unsupported. Queueing, Python parsing, telemetry, replay, and repair remain later work.
