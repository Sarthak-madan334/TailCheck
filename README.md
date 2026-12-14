# TailCheck

**Catch modeled latency regressions before they reach production.**

TailCheck is a local Rust tool for validating load-scoped performance contracts and analyzing supported operation graphs. It provides conditional SLO verdicts for explicitly independent execution, a shared resource-group slowdown model for direct-call fan-out, and unrestricted bounds for direct-call sequences and fan-out.

**Status:** M1 validation and M2 finite outcome composition are implemented. M3 supports capped finite joint-LP bounds for small direct-call graphs, conservative Fréchet fallbacks for larger graphs, and a resource-group slowdown tier for direct-call `parallel_all` graphs. Nested unrestricted analysis remains unsupported. Results are conditional on the supplied contract evidence and declared analysis tier.

## Why

Functional tests can pass while changes add fan-out, serial calls, retries or a slow critical path. Latency depends on measured distributions, load and dependence. Source alone cannot provide those. Missing/out-of-range evidence must not be treated as zero.

## Example

The example in [demo](doc/DEMO.md) illustrates a proposed conditional risk calculation. It is a design fixture, not a result from the current analyzer.

## Planned capabilities

- Versioned TOML DSL and execution IR (M1-M4).
- Outcome-aware analysis with independent, resource-group and unrestricted dependence tiers.
- Git diff, blast radius, JSON and CI exit codes.
- Later: restricted Python/replay (M5), telemetry/queue estimates (M6), repair evaluation (M7).

The CLI implements `init`, `validate`, and `analyze`. Select `--dependence-tier independent` only when independence is justified; use `--dependence-tier resource-group` for a root `parallel_all` whose dependencies declare shared slowdown states and conditional outcomes; use `--dependence-tier unrestricted` for a root sequence or `parallel_all` of direct calls. Small finite joint supports use a capped LP with checked dual bounds; larger supports use conservative Fréchet/union bounds. The legacy `--assume-independent` flag remains supported. Unsupported dependence shapes return an explicit diagnostic. Git diff remains planned.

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

Rust/Cargo, serde/TOML, and discrete PMFs underpin the current implementation. No LP solver is integrated. M1-M4 are release target; independent validation starts M1-M3. See [roadmap](doc/ROADMAP.md) and [doc/INDEX.md](doc/INDEX.md).

Results depend on supported behavior, valid distributions, matched load and dependence assumptions. Replay does not prove a percentile breach; M/G/1 mean wait is not p99. See [limitations](doc/LIMITATIONS.md). Related-work leads require primary-source verification; no first-of-kind claim is made. See [prior art](doc/PRIOR_ART.md) and [contributing](doc/CONTRIBUTING.md).

## Current implementation status

The analyzer preserves outcomes and applies configurable resource limits. Independent analysis uses outward-rounded probability bounds. Unrestricted analysis currently supports a call or a root sequence/`parallel_all` whose children are direct calls, using conservative event-level Fréchet/union bounds. It does not yet implement resource-group latent states, tighter joint sequential-sum bounds, or a joint LP. Queueing, Git revision analysis, Python parsing, telemetry, replay, and repair remain later work. Check CI before relying on build/test status.
