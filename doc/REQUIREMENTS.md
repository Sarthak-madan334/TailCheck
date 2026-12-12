# Testable requirements

## Scope

R1 versioned TOML and typed IR; R2 load/workload/deployment/provenance on dependency contracts; R3 preserve operation order, multiplicity, outcomes and shared conditions; R4 preserve probability mass; R5 sound verdict bounds; R6 three dependence tiers; R7 Git impact and load delta; R8 versioned JSON and deterministic exits; R9 never execute source; R10 independent validation begins M1; R11 cap resources; R12 restricted Python reports unsupported; R13 queue mean distinguished from tail; R14 repairs need semantic preconditions.

## Design

M1 parser/golden cases; M2 exact tiny-model oracle; M3 bound and LP cases; M4 Git/CLI integration; M5 parser safety; M6 simulator comparison; M7 repair preconditions.

## Acceptance and status

Requirements are proposed, not met. Map changes and evidence to stable IDs.


## Functional requirements

The tool must parse a versioned schema, preserve operation ordering and multiplicity, retain outcome labels and shared conditions, and tie dependency evidence to a workload and load range. It must distinguish invalid input from unsupported behavior. Diagnostics need stable codes and paths, and CLI exit behavior must be deterministic.

## Safety and correctness requirements

The tool must cap input size, parser depth, graph size, and future solver state. It must never execute analyzed source. Missing or mismatched evidence cannot produce a passing guarantee. Any probabilistic verdict must be sound under declared assumptions and verified against independent small-model cases.

## Milestone mapping

M1 implements schema, IR, contract checks, load-range checks, CLI validation, fixtures, and baseline CI. Probability composition and dependence bounds arrive later. Git comparison, Python parsing, replay, telemetry, and repair remain out of M1 scope.
