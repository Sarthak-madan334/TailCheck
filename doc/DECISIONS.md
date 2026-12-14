# Proposal decisions and open items

## Scope

Proposed: Rust core, TOML first, load-scoped contracts, three dependence tiers, conditional guarantees, independent validation, local-first, modular workspace, no mandatory AI.

## Design

Open: TailCheck registry name; tick/probability representation; failed/cancelled policy; parser/version; dirty-tree policy; schema unknown-key behavior.

## Acceptance and status

Record context, alternatives, rationale and consequences. Name availability remains unverified; check registry and collisions before publish.


## Decisions recorded by M1

The first implementation uses Rust, a Cargo workspace, strict TOML schema version 1, typed IDs, outcome-labelled dependency distributions, and load-scoped evidence. Deterministic maps make reports stable. Unknown operations return an unsupported diagnostic instead of being ignored. M1 validates structure and offered load but does not calculate latency risk.

## Open decisions

Schema evolution policy, exact meaning of background traffic, measurement expiry enforcement, serialization stability, and future probability arithmetic need explicit decisions before release. The current expected-load estimate for branches and mixtures is a structural approximation and must not be reused as a queueing model.

## Decision: MIT license and binary distribution

**Problem:** Workspace packages are intentionally unpublished and cannot be published as a dependent crates.io workspace. The project also lacked a license declaration and installable release artifact.

**Options considered:** Publish the Rust crates as a coordinated registry release; or distribute the CLI as a standalone binary with its source available in this repository.

**Decision:** Use the MIT license and distribute tagged standalone binaries through GitHub Releases. Keep implementation crates `publish = false`; users can also install the CLI from source with Cargo.

**Evidence:** The workspace dependency graph contains internal crates not published to crates.io. A standalone binary avoids an unsupported partial registry publication while preserving the local CLI workflow.

**Consequences:** Release assets are produced for x64 Linux, x64 Windows and the architecture of the macOS hosted runner. Release publication must wait for the PR checks and release workflow to succeed. The TailCheck crate name is not reserved and crates.io publishing is not part of this release.

## Decision record format

For each future decision, record the problem, options considered, selected option, evidence, consequences, and milestone. Revisit a decision when assumptions change, rather than silently changing established input semantics.

## Decision: Pin GitHub Actions by commit

**Problem:** Mutable action tags and branch refs can change the CI code without a change in this repository. The workflow also needs only read access and does not need checkout credentials after the checkout step.

**Options considered:** Keep major-version/branch refs; or pin each third-party action to a full commit SHA and update pins deliberately.

**Decision:** Use full commit SHAs with comments naming the reviewed upstream release/ref. Grant the workflow `contents: read` only and set `persist-credentials: false` for checkout. Review action changes and rerun CI when updating pins.

**Evidence:** The pins below were resolved from the actions' official repositories on 2026-12-14:

| Action | Reviewed ref | Pinned commit |
|---|---|---|
| [`actions/checkout`](https://github.com/actions/checkout/releases/tag/v4.4.0) | `v4.4.0` | `11d5960a326750d5838078e36cf38b85af677262` |
| [`dtolnay/rust-toolchain`](https://github.com/dtolnay/rust-toolchain/commit/e3de266d830a87de7ef0d2a8fd0427848d6e58f1) | `stable` | `e3de266d830a87de7ef0d2a8fd0427848d6e58f1` |
| [`Swatinem/rust-cache`](https://github.com/Swatinem/rust-cache/releases/tag/v2.9.3) | `v2.9.3` | `d1527c8f67ef9af357290475d4af4b0fab8f12e0` |

**Consequences:** Action implementation code stays fixed until a reviewed workflow change updates the SHA. The Rust toolchain action's `stable` input remains a moving compiler channel; pinning the action SHA does not pin the Rust compiler itself. This decision addresses workflow supply-chain drift, not fully reproducible compiler builds.

## Decision: Start unrestricted dependence with event bounds

**Problem:** A full joint-distribution solver would add numerical and resource-exhaustion risks before the solver certificates and variable limits are specified.

**Options considered:** Add a solver immediately; or first expose analytical event bounds for graph shapes where the endpoint miss is exactly a union of marginal events.

**Decision:** Implement outward-rounded Fréchet/union bounds for a root parallel-all of direct calls. Return an explicit unsupported error for other unrestricted shapes. Do not infer independence from resource-group IDs or use an unverified solver result for a definitive verdict.

**Evidence:** An independent exhaustive test enumerates all non-empty uniform supports for three Bernoulli event bits; the 20-call fixture yields bounds containing `[0.005, 0.10]`. The headline sequential fixture remains unsupported in unrestricted mode.

**Status update:** The initial event-bound-only decision was superseded by the finite joint-LP implementation documented below. LPs are limited to supported direct-call shapes, require independently checked dual bounds, and fall back conservatively when state/work caps are exceeded.

## Decision: Certify finite joint LP bounds with checked duals

**Problem:** An optimal-looking solver value or feasible primal assignment does not prove a one-sided probability bound.

**Decision:** Use the pure-Rust `microlp` solver only to obtain candidate dual solutions for each finite joint LP objective. Recompute every dual constraint and objective in TailCheck, widen for floating-point residuals and input probability intervals, and reject any result without an optimal solver status and independently valid dual. Cap joint-state count and aggregate model work; use analytic Fréchet bounds for larger direct-call graphs.

**Consequences:** Small finite direct-call graphs can receive tighter dependent-sum bounds; the bounded fallback may be wider. No solver result alone can produce a certified verdict.

## Decision: Make shared slowdown assumptions part of the resource contract

**Problem:** A resource-group label alone does not describe a shared latent slowdown or justify conditional independence.

**Decision:** Require explicit slowdown-state probability ranges, per-state conditional outcome PMFs, and `conditional_independence = true`. Validate the conditional mixture against the declared marginal, model conditional call-event unions within each group, and keep cross-group dependence unrestricted. Limit this tier to direct root parallel fan-out until broader operation semantics are available.

**Consequences:** Invalid or incomplete slowdown models are rejected. Dependencies can declare up to four resource-group factors; unknown cross-group relationships use conservative event extrema and Fréchet bounds. Unsupported shapes return an explicit inconclusive/unsupported result instead of inferring a joint law.
