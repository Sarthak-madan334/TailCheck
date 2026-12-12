# Revision comparison

## Scope

Resolve base/head to immutable commits and parse independently. Match explicit stable IDs first, then conservative structure/source location. Ambiguous mapping is reported, not forced.

## Design

Report changed contracts and operations, multiplicity/order, affected endpoints, reverse dependencies, offered-load delta and risk interval. Structural change is not itself a regression. Out-of-range load => INCONCLUSIVE.

## Acceptance and status

Git uses fixed argv, sanitized environment, timeout/output bounds. Define dirty tree, submodule and shallow clone behavior. Test rename, delete, contract-only change, ambiguous mapping and hostile paths.
