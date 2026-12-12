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
