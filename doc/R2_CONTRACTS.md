# R2 contract format

Root `schema_version = 2` enables versioned workload and deployment context while keeping the existing schema-version-1 parser available for old inputs. The v2 nested contract types each use `schema_version = 1`; unknown fields and unsupported versions are errors.

## Load assumptions

Every dependency has a `[dependencies.<id>.load_assumptions]` table with a version, unit, target rate, and inclusive min/max evidence range. The only supported unit is `requests_per_second`. These values must exactly match the dependency's `load_rps` and `load_range`; inconsistencies fail validation before analysis. The workload's `background_rps` remains an explicit rate and defaults to zero under the existing schema.

## Workload profile

Every workload has a `[workloads.<id>.profile]` table. It records an optional request mix (class weights summing to 1 within (10^{-9})), payload size in bytes, and/or a data-shape identifier. The mix defaults to an empty map, and at least one characteristic is required. At least one characteristic is required. The parser never normalizes mix weights.

## Deployment context

Every workload has a `[workloads.<id>.deployment_context]` table recording required environment and runtime, with optional region, instance type, paired CPU cores and memory in MiB, and a configuration fingerprint. Fingerprints must be 64 hexadecimal characters (SHA-256); raw configuration values are not accepted. Resource values must be finite/positive and supplied together.

## Provenance

Each load, workload-profile, deployment-context, and dependency evidence block has a provenance kind and non-empty source. Kinds are `measured`, `configured`, `inferred`, and `manual`. Legacy `synthetic` and `empirical` dependency provenance remains supported. Measured and empirical dependency outcome evidence requires a positive measurement sample count.

Optional v2 fields have no synthesized defaults. Missing required tables or fields, invalid units/ranges, inconsistent load values, empty sources, and unsupported contract versions are rejected with diagnostics. See [r2_contracts.toml](../examples/valid/r2_contracts.toml) for a complete input.
