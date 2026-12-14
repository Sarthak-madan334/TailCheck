# Three evidence tiers

## Scope

Independent composition only when asserted. Resource-group tier samples latent common slowdown and mixes conditional risk; conditional independence and parameter ranges require evidence. Unrestricted tier uses marginals, union bounds or capped finite LP. Cross-group dependence must be modeled or bounded.

## Design

Twenty all-of calls with p=.005: independence is 1-.995^20~9.54%; unrestricted interval [.5%,10%]. Proposal group model q?[.004,.0045], r=(.005-q)/(1-q), risk=q+(1-q)(1-(1-r)^20), approximately [1.445%,2.381%]. This is conditional, not universal.

## Acceptance and status

LP mass variables are nonnegative, sum to one, match justified marginals and optimize miss probability. Exponential state growth requires caps, solver verification and conservative fallback.


## Dependence tiers

Independent composition is valid only when the model explicitly justifies independence for the relevant variables. A resource-group model can represent a shared latent slowdown, but its parameter range and conditional-independence assumptions require evidence. The unrestricted tier uses only justified marginals and computes conservative bounds.

## Bounds and interpretation

For events with marginal probabilities `p_i`, the union probability is at least `max(p_i)` and at most `min(1, sum(p_i))`. These bounds may be wide, which is useful information about missing dependence evidence. A tighter bound requires additional constraints supported by measurements or a defensible system model.

## Implementation requirements

Preserve shared branch conditions and group identity through IR lowering. Do not independently combine calls merely because they have different names. Solver limits, numerical error, and missing constraints must lead to an inconclusive outcome. M1 stores some structural metadata but implements none of these probability bounds.

## M2 and current M3 implementation boundary

M2 supports explicitly asserted independent execution. The user-facing flag is an assumption and must be included in every result. The current M3 slice additionally supports unrestricted event bounds for a root sequence or parallel-all of direct calls, selected with `--dependence-tier unrestricted`. Parallel-all uses `[max(l_i), min(1, sum(u_i))]`; a sequence uses strong per-call events for a lower bound and `floor(deadline/n)` threshold events for an upper bound. Other unrestricted graph shapes remain unsupported. Resource-group identifiers still do not imply conditional independence, and a latent shared-slowdown model is not implemented.


## M2 dependency assumption

M2 composes stochastic operations only after the user passes `--assume-independent`. This asserts independent dependency outcomes, repeated executions, repeat-count selection, and branch choices when each is sampled. This is a global modeling assertion; it is not inferred from resource groups. Shared named branch conditions are detected and rejected because an independence assertion over dependency executions does not define a joint law for a reused condition. M3 will add explicit dependence tiers and sound bounds; none are implemented by this branch.
