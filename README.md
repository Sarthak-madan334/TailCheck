# TailCheck

**Catch modeled latency regressions before they reach production.**

TailCheck is a local Rust tool for validating load-scoped performance contracts and composing supported operation graphs. The M2 branch adds outcome-aware finite-distribution analysis, but does not yet compare Git revisions or provide certified SLO verdicts.

**Status:** M1 validation and M2 finite outcome composition are implemented on `m2-probability-composition`. M2 emits conditional outward-rounded probability bounds and PASS/FAIL only when the bound clears the declared budget. Results require the stated independence and load assumptions; unsupported cases remain explicit.

## Why

Functional tests can pass while changes add fan-out, serial calls, retries or a slow critical path. Latency depends on measured distributions, load and dependence. Source alone cannot provide those. Missing/out-of-range evidence must not be treated as zero.

## Example

The example in [demo](doc/DEMO.md) illustrates a proposed conditional risk calculation. It is a design fixture, not a result from the current analyzer.

## Planned capabilities

- Versioned TOML DSL and execution IR (M1-M4).
- Outcome-aware analysis with independent, resource-group and unrestricted dependence tiers.
- Git diff, blast radius, JSON and CI exit codes.
- Later: restricted Python/replay (M5), telemetry/queue estimates (M6), repair evaluation (M7).

The CLI currently implements `init`, `validate`, and the M2 `analyze` command on the M2 branch. Git diff remains planned.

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

Rust/Cargo, serde/TOML, discrete PMFs and capped LP solver are candidates subject to review. M1-M4 are release target; independent validation starts M1-M3. See [roadmap](doc/ROADMAP.md) and [doc/INDEX.md](doc/INDEX.md).

Results depend on supported behavior, valid distributions, matched load and dependence assumptions. Replay does not prove a percentile breach; M/G/1 mean wait is not p99. See [limitations](doc/LIMITATIONS.md). Related-work leads require primary-source verification; no first-of-kind claim is made. See [prior art](doc/PRIOR_ART.md) and [contributing](doc/CONTRIBUTING.md).

## Current implementation status

The `m2-probability-composition` branch contains M1 structural validation and an initial M2 finite-PMF composition engine with an `analyze` command. The engine preserves outcomes, handles the documented supported subset, and uses explicit independence and configurable resource limits. The CLI currently returns the sound universal miss interval [0, 1] and `INCONCLUSIVE` because proof-grade outward-rounded arithmetic is not implemented. This branch does not provide a formal SLO pass/fail verdict. M3 dependence analysis, queueing, Git revision analysis, Python parsing, telemetry, replay, and repair remain later work. Check the branch CI before relying on build/test status
