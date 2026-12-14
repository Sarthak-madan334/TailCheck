# Dependence model

## Evidence tiers

Independent composition is valid only when the user explicitly asserts independence. Resource groups do not imply independence by themselves.

`--dependence-tier resource-group` applies to a root `parallel_all` of direct calls whose dependencies declare shared slowdown-state probability ranges and conditional outcome distributions. A dependency may use up to four resource-group factors and gives a distribution for every joint state assignment. The joint state probability set must admit a mixture preserving each declared marginal. Calls are combined conditionally only under explicit independence assertions. Dependencies affected by multiple groups use conservative min/max conditional event risks before Fréchet/union composition; no cross-group independence is inferred.

`--dependence-tier unrestricted` supports a direct call or a root sequence/parallel-all of direct calls. For finite supports under internal state/work caps, the analyzer optimizes endpoint events over all joint distributions matching the call marginals. Each bound comes from a dual LP solution whose feasibility is checked independently. Floating point input uncertainty and certificate residuals widen the answer. If the Cartesian state space exceeds the cap, the analyzer falls back to conservative event-level bounds. Other graph shapes return `UNSUPPORTED`.

## Bounds

For event marginals `p_i`, a union lies between `max(p_i)` and `min(1, sum(p_i))`. This is the large-support fallback and may remain wide. The finite LP can tighten these bounds for direct sequential sums and parallel events without asserting independence.

In the resource-group tier, conditional event risks are combined under conditional independence within a state, then mixed over the state probability ranges. Bounds between distinct groups use Fréchet/union bounds because their relationship is unknown.

## Limits and evidence

The LP caps joint states and aggregate optimization work; solver timeouts, numerical errors, or unverifiable certificates produce an inconclusive result. Slowdown models cap states and conditional support. Conditional distributions must be normalized, must match the declared state ids, and must admit a common state-probability mixture compatible with the declared marginal. Invalid models are rejected during contract validation.

All outcomes remain conditional on the declared distributions, load ranges, slowdown-state ranges, and independence claims. Empirical confidence bounds and broader operation-graph semantics remain separate requirements.
