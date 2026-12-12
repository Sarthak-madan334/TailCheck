# Five-minute synthetic definite FAIL

## Scope

Checkout D=200ms, budget=1%. Base product: 40ms with .995 or 250ms with .005; base miss .50%, PASS. Head adds serial risk_check: 30ms with .98 or 250ms with .02. Fast+fast=70ms; either slow misses.

## Design

Without dependence assumptions, head interval [max(.5%,2%), min(1,.5%+2%)]=[2%,2.5%], above budget: FAIL. Independence estimate is 2.49%, estimate only. Both calls succeed; product and risk each 100 RPS; risk contract is calibrated at head load, synthetic/no background, overhead ignored.

## Acceptance and status

Replay 40+250=290ms shows a possible slow run; interval establishes FAIL. Planned commands/output are not measured tool results.


## Walkthrough

The example models a checkout endpoint with a 200 ms deadline and a 1% miss budget. The baseline product dependency has a 0.5% slow outcome. A changed path adds a risk check with a 2% slow outcome. The fixture assumes both calls succeed and uses synthetic distributions to make the arithmetic inspectable.

Without a dependence assumption, the probability that either dependency is slow is bounded below by the larger marginal, 2%, and above by the sum, 2.5%. This interval is entirely above the 1% budget, so the modeled change is a conditional failure. Independence gives a point estimate of 2.49%, but that estimate is not the robust result.

## Running and interpreting

The fixture describes the intended analysis demonstration. The M1 CLI currently validates schema and load ranges only. It does not reproduce the risk interval above. Run `tailcheck validate` to check input structure, and treat the arithmetic here as a design example until the later verifier exists.
