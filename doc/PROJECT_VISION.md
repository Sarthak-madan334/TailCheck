# Problem and intended users

## Scope

Functional tests can pass while changes add fan-out, sequential calls, retries or slow critical paths. Developers need review-time evidence under declared workload and dependency contracts.

## Design

Local, Git-centric and conditional analysis. No universal static analysis, production guarantee, source execution, deployment, mandatory hosted service, dashboard or AI.

## Acceptance and status

A passing bound must be sound for the model. A scenario shows possibility, not p99. Missing, stale, mismatched or unsupported evidence must not be treated as zero.


## User problem

A code change can add serial work, fan-out, repeated calls, retries, or slower dependency outcomes while functional tests continue to pass. Developers need a review-time way to reason about that behavior using explicit traffic and dependency evidence. A source-only guess cannot establish a production tail guarantee.

## Product principles

TailCheck is local-first, explainable, and conditional on stated assumptions. It must show where evidence applies, preserve failures and shared conditions, and report uncertainty. It should never execute analyzed source or turn missing measurements into zero. Unsupported behavior should produce a clear diagnostic.

## Success criteria

A useful release should explain the affected endpoint, changed work, load assumptions, evidence range, and basis for each finding. Independent reference cases should test the analyzer. M1 provides schema and structural validation only, so it is the foundation rather than the complete product.
