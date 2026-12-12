# Five-minute synthetic definite FAIL

## Scope

Checkout D=200ms, budget=1%. Base product: 40ms with .995 or 250ms with .005; base miss .50%, PASS. Head adds serial risk_check: 30ms with .98 or 250ms with .02. Fast+fast=70ms; either slow misses.

## Design

Without dependence assumptions, head interval [max(.5%,2%), min(1,.5%+2%)]=[2%,2.5%], above budget: FAIL. Independence estimate is 2.49%, estimate only. Both calls succeed; product and risk each 100 RPS; risk contract is calibrated at head load, synthetic/no background, overhead ignored.

## Acceptance and status

Replay 40+250=290ms shows a possible slow run; interval establishes FAIL. Planned commands/output are not measured tool results.
