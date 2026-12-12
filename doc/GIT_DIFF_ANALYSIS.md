# Revision comparison

## Scope

Resolve base/head to immutable commits and parse independently. Match explicit stable IDs first, then conservative structure/source location. Ambiguous mapping is reported, not forced.

## Design

Report changed contracts and operations, multiplicity/order, affected endpoints, reverse dependencies, offered-load delta and risk interval. Structural change is not itself a regression. Out-of-range load => INCONCLUSIVE.

## Acceptance and status

Git uses fixed argv, sanitized environment, timeout/output bounds. Define dirty tree, submodule and shallow clone behavior. Test rename, delete, contract-only change, ambiguous mapping and hostile paths.


## Comparison process

Resolve both revisions to immutable commit IDs. Parse each revision independently with the same schema and tool version. Compare operation structure and contract changes, then map affected nodes to endpoints through stable IDs. Structural edits may affect load or latency, but their presence alone does not prove a regression.

## Ambiguity and safety

If node matching is ambiguous, report the ambiguity rather than selecting a convenient match. Keep Git invocation argument-based, bound execution time and output, sanitize environment variables, and treat repository content as untrusted. Shallow history, renamed files, submodules, dirty worktrees, and missing base revisions require explicit behavior.

## M1 status

The current implementation has no Git revision reader or diff command. These requirements belong to a later milestone and must be covered by isolated repository fixtures before release.
