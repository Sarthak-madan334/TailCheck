# TailCheck

**Catch modeled latency regressions before they reach production.**

TailCheck is a proposed local, Git-centric tool for checking whether a code change can breach a latency/reliability budget under explicitly declared workload and dependency contracts. It models supported behavior, compares base/head revisions and reports conditional risk with assumptions and reproducible evidence.

> **Status:** proposal only; not implemented or benchmarked. Commands and demo output are specifications/fixtures. TailCheck is provisional; crate availability is unverified. MIT is proposed, not adopted.

## Why

Functional tests can pass while changes add fan-out, serial calls, retries or a slow critical path. Latency depends on measured distributions, load and dependence. Source alone cannot provide those. Missing/out-of-range evidence must not be treated as zero.

## Example

At 200ms deadline and 1% budget, base miss is .50%. Head adds a dependency with 2% slow outcomes; unrestricted risk is [2.00%,2.50%], a conditional FAIL. Synthetic fixture only; see [demo](doc/DEMO.md).

## Planned capabilities

- Versioned TOML DSL and execution IR (M1-M4).
- Outcome-aware analysis with independent, resource-group and unrestricted dependence tiers.
- Git diff, blast radius, JSON and CI exit codes.
- Later: restricted Python/replay (M5), telemetry/queue estimates (M6), repair evaluation (M7).

Planned commands include tailcheck validate and tailcheck diff; they are not installable yet.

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

