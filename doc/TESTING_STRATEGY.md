# Correctness and independent evidence

## Scope

Unit/golden/integration tests, exhaustive tiny-model oracle, property-based invariants, numerical boundary tests, parser unsupported cases, deterministic replay and adversarial/fuzz tests. Invariants: PMF mass one, CDF monotone, sound bounds contain exact risk, outcomes preserved, unsupported never PASS.

## Design

Independent simulator must share no analyzer lowering, PMF composition or verifier. Test load mismatch, solver failure, resource limits, malicious paths and telemetry secrets. Any bound violation blocks guarantee claims; abstentions counted separately.

## Acceptance and status

undefined
