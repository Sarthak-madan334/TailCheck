# TailCheck

**Catch modeled latency regressions before they reach production.**

TailCheck is a proposed local, Git-centric tool for checking whether a code change can breach a latency/reliability budget under explicitly declared workload and dependency contracts. It models supported behavior, compares base/head revisions and reports conditional risk with assumptions and reproducible evidence.

 > **Status:** M1 and an initial M2 implementation are present on the `m2-probability-composition` branch. M2 analysis currently returns `INCONCLUSIVE` with the sound universal interval `[0, 1]` because certified arithmetic is not implemented. It does not provide formal SLO pass/fail verdicts.

## Why

Functional tests can pass while changes add fan-out, serial calls, retries or a slow critical path. Latency depends on measured distributions, load and dependence. Source alone cannot provide those. Missing/out-of-range evidence must not be treated as zero.

## Example

At 200ms deadline and 1% budget, base miss is .50%. Head adds a dependency with 2% slow outcomes; unrestricted risk is [2.00%,2.50%], a conditional FAIL. Synthetic fixture only; see [demo](doc/DEMO.md).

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

The `m2-probability-composition` branch contains M1 structural validation and an initial M2 finite-PMF composition engine with an `analyze` command. The engine preserves outcomes, handles the documented supported subset, and uses explicit independence and configurable resource limits. The CLI currently returns the sound universal miss interval [0, 1] and `INCONCLUSIVE` because proof-grade outward-rounded arithmetic is not implemented. This branch does not provide a formal SLO pass/fail verdict. M3 dependence analysis, queueing, Git revision analysis, Python parsing, telemetry, replay, and repair remain later work. Check the branch CI before relying on build/test status.
