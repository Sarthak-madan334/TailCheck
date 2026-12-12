# Outcome-aware probability and verdicts

## Scope

Miss event M=(T>D) OR failed/timed-out/cancelled. Report error rate separately. p99 deadline D and budget epsilon means P(M)<=epsilon. Independent sequence uses convolution; independent all-of max CDF is product of branch CDFs. Branches/counts condition on shared variables.

## Design

Integrate over every count PMF value; do not use mean count. Retry/timeout/hedge preserve outcome and cancellation. For union events with no dependence assumptions: max(p_i)<=risk<=min(1,sum p_i). Finite LP optimizes mass of miss states subject to justified marginal constraints.

## Acceptance and status

Exact or outward-rounded proof arithmetic only. For bound [L,U], PASS iff U<=budget; FAIL iff L>budget; else INCONCLUSIVE. Invalid and unsupported are separate. Never certify an estimate.
