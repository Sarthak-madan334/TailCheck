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

## M2 implemented subset

The analysis crate composes finite PMFs under an explicit independent-execution assertion. Sequential durations add and stop accumulating after an unsuccessful result. Parallel-all durations use the maximum child duration. A repeat count PMF is evaluated for every count and mixed by its declared mass. Retry is modeled as independent attempts and only configured retryable outcomes trigger another attempt. Timeout with continuing work and hedge with continuing work are unsupported because their residual load is not represented in the endpoint PMF.

M2 widens the calculated miss mass by a floating-point summation allowance. This is a conservative engineering interval, not a formal proof certificate. The CLI reports bounds and assumptions. M3 remains necessary for dependence bounds and stronger numerical guarantees.


## M2 operation rules and limits

Sequential nodes execute children in order and stop on the first non-success result; elapsed time ends at that result. Parallel-all nodes wait for all children and report the maximum completion duration. A successful result on any hedge side wins as soon as it completes; a failed side does not end the hedge while the other side is running. If both hedge sides fail, the composed result waits for both and retains an unsuccessful outcome. Retries stop on success or any outcome outside the configured retryable set, include backoff before each subsequent attempt, and return the final attempt outcome when attempts are exhausted. The optional retry deadline caps elapsed duration and produces timeout when exceeded.

A timeout maps slow completion to a timeout at its deadline. Continuing timeout work is unsupported. Continuing hedge work is unsupported. Branch weights mix the selected arm probabilities. Repeated use of the same named condition is unsupported because the schema does not provide a joint condition law. Bounded unknown repeat counts are unsupported; finite distributions are integrated point by point. Zero probability arms are valid but contribute no mass. All supports and probability totals are validated at every PMF boundary. Analysis work and support caps fail closed.

M2 separately reports latency-tail and unsuccessful-outcome probabilities. Its current floating-point widening is an engineering allowance, not a certified directed-rounding proof; verdicts therefore describe the implemented model and must not be represented as a formal guarantee. A sound proof-grade arithmetic backend and dependence bounds remain later work.


## Certified-bound status

The current composer uses finite floating-point PMFs and exposes estimated helper calculations for tests and diagnostics. Those values do not constitute proof-grade bounds. Endpoint evaluation therefore returns the universally sound interval `[0, 1]`, and the CLI verdict is `INCONCLUSIVE`. No estimated result may produce PASS or FAIL. Proof-grade outward rounding is required before those verdicts can be enabled.
