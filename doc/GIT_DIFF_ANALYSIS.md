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

## M4 CLI behavior

`tailcheck diff --repo PATH --base REV --head REV [--merge-base] [--config FILE] [--base-config FILE] [--head-config FILE] [--dependence-tier TIER] [--format json]` reads committed blobs with Git plumbing commands. Revisions are immediately resolved to commit hashes. It does not check out revisions or inspect unstaged files. The same repository-relative config path is parsed independently from both commits by default; `--base-config` and `--head-config` support a config rename or location change. An absent or invalid config is an input error. `--merge-base` requires the merge base to exist locally and reports a shallow-history diagnostic otherwise.

Git runs with fixed argument arrays, an empty inherited environment except `PATH` and Windows `SYSTEMROOT`, prompts disabled, a ten-second timeout, and bounded stdout. External diff and text conversion are disabled. Config paths reject absolute paths, drive prefixes and traversal. Changed files are parsed as NUL-delimited name-status records, including renames and spaces.

The endpoint semantic fingerprint follows operation child edges and omits source spans and generated node IDs. Endpoint/SLO, operation, and referenced dependency contract changes are reported with affected dependency IDs. Head and base are analyzed under the same selected dependence tier. The reported change interval is `[head.lower - base.upper, head.upper - base.lower]`. Workload, load, deployment, provenance, SLO, and dependence assumption changes are labeled incompatible and do not produce a comparable regression verdict. Unmodeled workload profiles and unsupported graph shapes stay inconclusive/unsupported. The command reports added and removed endpoints explicitly.

JSON schema version 1 includes resolved hashes, changed files, semantic endpoint changes, risk intervals, diagnostics, and the process exit code. Exit aggregation uses the documented precedence `3 > 1 > 4 > 2 > 0`. The pull-request workflow has read-only repository permission, uses `pull_request`, pinned actions, no secrets, and passes event SHAs through environment variables rather than interpolating them into shell syntax.

## Known M4 limits

The caller supplies config paths explicitly; the tool does not auto-discover them. Changed semantic nodes are summarized by endpoint-relative operation paths rather than source-line ranges. The repository workflow exercises the passing sample contract at `examples/valid/single_dependency.toml` and prints JSON in the job log; it does not post comments or upload artifacts. Independent fixture/security coverage is still required before claiming full M4 readiness.
