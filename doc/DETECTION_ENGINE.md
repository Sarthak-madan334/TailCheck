# Structural and probabilistic detectors

## Scope

Tail amplification composes risk bounds; fan-out counts calls and estimates offered rate; N+1 recognizes repeated calls in modeled loops; serial bottleneck composes ordered path; retries expand attempts/load; timeout mismatch checks deadlines/cancellation; cache mixture models hit/miss; data fan-out integrates count PMF; saturation is M6 estimate.

## Design

Each detector reports inputs, method, assumptions, false-positive risks, unsupported cases and source span. Structural warning is not an SLO failure. Only sound bounds establish conditional PASS/FAIL.

## Acceptance and status

Acceptance examples: warning-only fan-out, definite synthetic FAIL, mismatched-load INCONCLUSIVE, unresolved dynamic dispatch.
