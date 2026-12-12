# Conditional evidence limits

## Scope

Results depend on workload, load, deployment, contract accuracy, outcome definitions and dependence assumptions. Traces can be biased; unrestricted bounds can be wide; replay is model-only; queue assumptions limit tail claims.

## Design

Initial Python is narrow; dynamic dispatch, broad framework injection, callbacks and unbounded loops unsupported. Finite LP grows exponentially. Numerical proof/solver assurance not implemented. Git matching can be ambiguous.

## Acceptance and status

Stale contracts can cause false confidence; conservative bounds can over-warn. Every report states assumptions and unsupported reasons.
