# Versioned TOML frontend

## Scope

Top-level schema_version; named workload, endpoint, dependency, resource group and count contracts. Endpoint has workload, deadline and miss budget. Every dependency has workload, total load including background or utilization+capacity, deployment, traffic class, resource group, source and outcomes.

## Design

Use explicit kinds for call, sequence, parallel-all, repeat, branch, mixture, retry, timeout and hedge. No implicit independence. Validate normalized PMFs, references, bounds and supported schema version. Invalid input differs from unsupported program behavior.

## Acceptance and status

Canonical schema must define fields/defaults/unknown-key policy before implementation. Positive and negative fixtures for every operation.
