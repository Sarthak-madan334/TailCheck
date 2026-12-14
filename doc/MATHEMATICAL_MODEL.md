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

## M2 finite probability arithmetic

M2 composes finite duration/outcome PMFs under an explicit independence assertion. Each interior f64 probability represents a real input enclosed by its adjacent floating-point values; zero and one are exact. Nonnegative interval products and sums are widened to adjacent representable values at every operation. A distribution is valid only when its total interval contains one. The validator does not use an absolute epsilon, renormalize inputs, or prune positive-probability support. Exact zero-weight rows may be omitted because they carry no mass. Endpoint miss, latency-only miss, and unsuccessful-outcome probabilities sum the corresponding intervals outward. These bounds are conditional on the declared contracts and independence assertion.

Sequential execution stops at the first non-success. Parallel-all waits for every child and uses maximum duration with explicit unsuccessful outcome precedence. Repeat integrates every finite count. Retry handles eligible retryable outcomes, backoff, attempts, and an optional global deadline. Timeout and hedge return UNSUPPORTED when continuing work requires an unmodeled joint effect. Repeated shared branch conditions and bounded-unknown count laws are unsupported. PASS only follows a sound upper bound within budget; FAIL only follows a sound lower bound above budget. Otherwise analysis is inconclusive.

## M2 review fixes

The TOML frontend rejects a non-boundary decimal that rounds to binary zero or one. This prevents an underflowed positive failure mass from disappearing before probability composition. Zero and one remain valid when the literal denotes the exact boundary. Public PMFs are serialized but cannot be deserialized into unchecked interval state.

## R5 verdict scope

For the computed miss interval `[L,U]` and SLO budget `e`, PASS requires `U <= e`; FAIL requires `L > e`; otherwise the verdict is INCONCLUSIVE. Bounds and budgets must be finite probabilities, and bounds must satisfy `0 <= L <= U <= 1`; malformed bounds produce INVALID with a diagnostic. The CLI preserves the dependency provenance, sample count, target load and validated load interval used for each endpoint.

The arithmetic interval encloses floating-point probability mass. It is conditional on the declared dependency distributions applying over their validated load ranges and on the explicit independence assumption. Empirical or measured distributions do not include confidence intervals in schema v1, so TailCheck widens endpoint risk, latency-miss and unsuccessful-outcome bounds to `[0,1]` for those inputs. A workload profile mix that is not represented in the execution graph is treated the same way. Neither a sample histogram nor an unmodeled request mix can therefore justify PASS or FAIL. Future statistical or workload approximations must supply conservative bounds before they can narrow this fallback.

Only `retryable_error` may trigger another retry; success, terminal error, timeout, and cancellation stop immediately. The final exhausted retryable attempt retains that outcome. Resource work is charged cumulatively per endpoint, and equal retry states are combined after each attempt.

## M3 dependence-aware analysis

For small finite direct-call supports, the unrestricted tier constructs the Cartesian joint atoms, constrains atom masses to match each normalized marginal, and minimizes/maximizes a Boolean endpoint-event objective. The reported bounds use dual solutions: one gives a lower bound for minimization, the other an upper bound for maximization. The implementation checks every dual inequality and widens objectives for arithmetic residuals and adjacent-float input intervals. Solver status alone is never treated as a certificate. Joint states and aggregate LP work are capped before model construction.

For larger finite supports, a direct call, root `parallel_all`, or root sequence uses conservative event-level Fréchet/union bounds. In a sequence of `n` calls and deadline `D`, any call failure or duration greater than `D` implies endpoint miss; a successful sum greater than `D` requires at least one call duration greater than `floor(D/n)`. These bounds can be wide but do not assume dependence. Nested unrestricted graphs remain unsupported.

The resource-group tier is limited to root `parallel_all` operations of direct calls. Within a group and shared slowdown state, declared conditional independence combines per-call event risks; state probability ranges mix those risks with interval arithmetic. Different groups are combined with Fréchet/union bounds. Contract validation checks that a common state-probability vector within the declared ranges can preserve each declared marginal. The tier does not infer independence between groups or support one dependency conditioned on multiple group states.
