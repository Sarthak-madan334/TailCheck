# Optional M6 OTLP import

## Scope

Import selected spans locally into version-controlled contract candidates. Map dependency, workload, deployment, time, status and duration. Preserve provenance, sampling, missing spans, clock skew, aggregation and uncertainty. Trace samples may not represent tail.

## Design

Sanitize attributes; avoid secrets/payloads and raw span export by default. Detect load drift. Correlation estimates need enough data and intervals. No hosted collector required for MVP.

## Acceptance and status

Test malformed/oversize payloads, cardinality, secrets, sanitization and drift. Require user action to write candidates.
