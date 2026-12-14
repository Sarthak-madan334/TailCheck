# Proposal decisions and open items

## Scope

Proposed: Rust core, TOML first, load-scoped contracts, three dependence tiers, conditional guarantees, independent validation, local-first, modular workspace, no mandatory AI.

## Design

Open: MIT license adoption; TailCheck registry name; tick/probability representation; failed/cancelled policy; parser/version; MSRV; dirty-tree policy; schema unknown-key behavior.

## Acceptance and status

Record context, alternatives, rationale and consequences. Name availability remains unverified; check registry and collisions before publish.


## Decisions recorded by M1

The first implementation uses Rust, a Cargo workspace, strict TOML schema version 1, typed IDs, outcome-labelled dependency distributions, and load-scoped evidence. Deterministic maps make reports stable. Unknown operations return an unsupported diagnostic instead of being ignored. M1 validates structure and offered load but does not calculate latency risk.

## Open decisions

The license remains unadopted. Schema evolution policy, exact meaning of background traffic, measurement expiry enforcement, serialization stability, and future probability arithmetic need explicit decisions before release. The current expected-load estimate for branches and mixtures is a structural approximation and must not be reused as a queueing model.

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
