# Structural and probabilistic detectors

## Scope

Tail amplification composes risk bounds; fan-out counts calls and estimates offered rate; N+1 recognizes repeated calls in modeled loops; serial bottleneck composes ordered path; retries expand attempts/load; timeout mismatch checks deadlines/cancellation; cache mixture models hit/miss; data fan-out integrates count PMF; saturation is M6 estimate.

## Design

Each detector reports inputs, method, assumptions, false-positive risks, unsupported cases and source span. Structural warning is not an SLO failure. Only sound bounds establish conditional PASS/FAIL.

## Acceptance and status

Acceptance examples: warning-only fan-out, definite synthetic FAIL, mismatched-load INCONCLUSIVE, unresolved dynamic dispatch.


## Detector inputs and outputs

A detector should consume the validated operation graph, contract distributions, workload, load evidence, and endpoint budget. Its result should identify the affected endpoint and operations, show the computation and assumptions, and distinguish a warning from a mathematically supported verdict. Missing evidence must remain visible.

## Planned detectors

Tail amplification studies how small dependency tails combine. Fan-out checks downstream call counts and load. N+1 identifies repeated calls within modeled loops. Serial path analysis sums ordered work. Retry analysis accounts for eligible outcomes and extra attempts. Timeout and hedge analysis must model cancellation and continuing work. Cache mixtures and count distributions must retain their probabilities.

## M1 status

M1 implements structural call multiplicity and load-range validation. It does not run the probabilistic detectors listed above. A structural alert is not an SLO failure, and a valid configuration is not an SLO pass.
