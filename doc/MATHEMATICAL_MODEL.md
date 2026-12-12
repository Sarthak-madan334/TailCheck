# Outcome-aware probability and verdicts

## Scope

Miss event M=(T>D) OR failed/timed-out/cancelled. Report error rate separately. p99 deadline D and budget epsilon means P(M)<=epsilon. Independent sequence uses convolution; independent all-of max CDF is product of branch CDFs. Branches/counts condition on shared variables.

## Design

Integrate over every count PMF value; do not use mean count. Retry/timeout/hedge preserve outcome and cancellation. For union events with no dependence assumptions: max(p_i)<=risk<=min(1,sum p_i). Finite LP optimizes mass of miss states subject to justified marginal constraints.

## Acceptance and status

Exact or outward-rounded proof arithmetic only. For bound [L,U], PASS iff U<=budget; FAIL iff L>budget; else INCONCLUSIVE. Invalid and unsupported are separate. Never certify an estimate.


## Events and distributions

Represent dependency latency with a discrete distribution over duration and outcome. For deadline `D`, a miss event includes latency greater than `D` or a terminal unsuccessful outcome, according to the selected policy. Keep error probability distinct from latency-tail probability so a successful slow call and a failed fast call remain distinguishable.

## Composition

For sequential independent durations, latency is a sum and requires convolution. For all-of parallel work, completion time is a maximum, with explicit failure and cancellation semantics. Repeats must integrate over every count probability. Replacing a count distribution with its mean can change tail probability and is not valid for exact analysis.

## Numerical guarantees

A later verifier must use exact arithmetic or outward-rounded bounds where needed. It must check probability mass, monotone CDFs, support limits, and numerical error. M1 stores distributions but implements no mathematical composition or endpoint verdict.
