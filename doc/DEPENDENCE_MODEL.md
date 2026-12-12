# Three evidence tiers

## Scope

Independent composition only when asserted. Resource-group tier samples latent common slowdown and mixes conditional risk; conditional independence and parameter ranges require evidence. Unrestricted tier uses marginals, union bounds or capped finite LP. Cross-group dependence must be modeled or bounded.

## Design

Twenty all-of calls with p=.005: independence is 1-.995^20≈9.54%; unrestricted interval [.5%,10%]. Proposal group model q∈[.004,.0045], r=(.005-q)/(1-q), risk=q+(1-q)(1-(1-r)^20), approximately [1.445%,2.381%]. This is conditional, not universal.

## Acceptance and status

LP mass variables are nonnegative, sum to one, match justified marginals and optimize miss probability. Exponential state growth requires caps, solver verification and conservative fallback.
