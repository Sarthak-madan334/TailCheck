# Optional M6 OTLP import

## Scope

Import selected spans locally into version-controlled contract candidates. Map dependency, workload, deployment, time, status and duration. Preserve provenance, sampling, missing spans, clock skew, aggregation and uncertainty. Trace samples may not represent tail.

## Design

Sanitize attributes; avoid secrets/payloads and raw span export by default. Detect load drift. Correlation estimates need enough data and intervals. No hosted collector required for MVP.

## Acceptance and status

Test malformed/oversize payloads, cardinality, secrets, sanitization and drift. Require user action to write candidates.


## Data flow

A later importer may convert selected local spans into contract candidates. It should map service identity, workload, deployment, timestamps, duration, status, and observed load while preserving sampling and source provenance. Generated candidates should be reviewable before entering version control.

## Privacy and quality

Trace data can contain identifiers, secrets, or sensitive payload attributes. Minimize fields, redact sensitive values, bound input size and cardinality, and avoid raw trace export by default. Sampling, clock skew, missing spans, aggregation, and traffic drift can bias tail estimates.

## Evidence policy

Telemetry does not automatically become a valid latency contract. Retain the measurement window and load range, expose uncertainty, and identify stale or mismatched evidence. Telemetry import is a later milestone and is absent from M1.
