# M3 implementation report

## Status

M3 is in progress and is **not ready for M4**. This report describes only the implemented subset; it is not a claim that the full milestone acceptance criteria are met.

## Implemented in this branch

- Preserved M2's explicitly independent finite-PMF composition and conditional verdicts.
- Added CLI selection of `--dependence-tier independent|unrestricted`; the legacy `--assume-independent` flag remains supported.
- Added unrestricted event-level bounds for a root call, root sequence, or root `parallel_all` containing direct calls. Deadline-miss, latency-miss, and unsuccessful events use marginal Fréchet/union bounds with outward-rounded upper sums. Sequential sums use strong-event lower bounds and a `floor(deadline/n)` per-call upper threshold.
- Nested unrestricted graphs return `UNSUPPORTED` and cannot flow through independent composition.
- Included the selected evidence tier in text and JSON output.

## Mathematical method and evidence

For event marginal intervals `[l_i,u_i]`, the union is bounded by `[max(l_i), min(1, sum(u_i))]`. A root parallel-all misses exactly when at least one direct child misses. For a root sequence, any individual call failure or duration above the whole deadline implies endpoint miss; a sum above the deadline implies some duration exceeds `floor(deadline/n)`. The finite enumeration verifies Fréchet/union containment for every non-empty uniform support of three Bernoulli event bits. The 20-call fixture checks bounds containing `.005` to `.10`; the sequential headline fixture checks bounds containing `.02` to `.025` and a conditional FAIL.

## Security and resource handling

The implementation caps direct call count, per-contract support, and cumulative work before/while scanning the graph and contracts. Non-finite or invalid probability mass is rejected by the existing PMF validator. Nested graphs are rejected instead of recursively expanding a joint state space. No new dependencies or unsafe code were added.

## Performance

No benchmark or peak-memory measurement was taken. Work is linear in the number of direct call occurrences plus the number of outcome rows scanned, aside from the existing PMF validation/aggregation cost for each contract. No performance improvement is claimed.

## Tests and checks

- Added exhaustive small joint-distribution containment tests.
- Added the 20-call unrestricted fan-out bound test and sequential headline fixture test.
- Added an unsupported nested-graph test and CLI fixture tests checking tier, bounds, and verdict.
- `cargo fmt --all -- --check`: passed.
- `cargo check --workspace --all-targets --locked`: passed.
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: passed.
- `cargo test --workspace --all-targets --locked`: passed.
- `cargo test --workspace --doc --locked`: passed.
- `cargo build --workspace --release --locked`: passed.
- `cargo doc --workspace --no-deps --locked`: passed.
- `cargo audit --file Cargo.lock`: passed; no advisory findings.

## Outstanding M3 work

- Resource-group latent slowdown states, conditional distributions, parameter uncertainty, and preservation/validation of declared marginals.
- Tighter unrestricted sequential-sum (Makarov or equivalent) bounds and dependence-aware nested-operation semantics.
- Capped joint-distribution optimization and independently verified certificates; no LP solver is currently present.
- Full integration of call dependencies, shared conditions, branch/count laws, retry, timeout, hedge, and unknown operations across dependence tiers.
- Load/workload compatibility checks for changed downstream call multiplicity.
- M6 exclusion confirmation through behavior, and a review of all operation verdict semantics.
- Complete security, numerical, RAM/time, and independent-oracle review for all tiers.

## M4 readiness

**NOT READY FOR M4.** The direct-call sequential and parallel subsets are conservative and have independent finite-state evidence, but the required resource-group tier, tighter dependent sums, nested operations, and certified joint optimization are still missing.
