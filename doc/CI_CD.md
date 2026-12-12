# GitHub Actions proposal

## Scope

M4 workflow builds supported targets, runs format/lint/unit/integration/oracle checks, then compares PR base/head. Cache by lockfile/toolchain; pin reviewed action revisions. Least privilege; no write secrets for fork PRs.

## Design

Preserve result exit semantics. Policy decides if INCONCLUSIVE/UNSUPPORTED blocks. Missing base ref is explicit error, not empty diff. Release needs dependency/license/security audit, reproducible tags and checksums.

## Acceptance and status

undefined
