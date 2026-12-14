# Threat model and controls

## Scope

Untrusted repos, malformed TOML, parser/LP exhaustion, traversal, symlink escape, malicious Git config, shell injection, telemetry privacy and dependency supply chain.

## Design

Never execute source. Git fixed argv, sanitized environment, timeout/output cap. Canonicalize paths; bound bytes, depth, nodes, PMF support, states and runtime; fail closed. Redact secrets; avoid raw trace export. Fuzz parsers and audit dependencies.

## Acceptance and status

Controls are requirements, not a complete security audit claim. The M3/M4 reviews checked parser and analysis resource caps, Git process boundaries and path validation, and ran `cargo audit` against the locked dependency graph. They do not assess future Python, telemetry or repair surfaces, and are not a formal proof of security. The repository-level [security policy](../SECURITY.md) describes private vulnerability reporting; confirm GitHub private reporting is enabled in repository settings before publishing.


## Input and process boundaries

TOML files and future source repositories are untrusted input. Enforce byte, depth, node, support, and execution limits before expensive work. Never import or run application source. Future Git commands must use fixed argument arrays, a sanitized environment, explicit timeouts, and bounded output.

## Filesystem and data handling

Canonicalize paths before writes and guard against traversal and symlink escape. `init` must not overwrite an existing file without explicit force. Avoid printing secrets from environment variables, repository content, or telemetry. If telemetry ingestion is added, minimize attributes and avoid collecting payloads by default.

## Supply chain and reporting

Review dependencies, licenses, action versions, and permissions. Pin third-party GitHub Actions to full commit SHAs and annotate each pin with the reviewed upstream release or ref. Declare the minimum workflow token permissions; validation workflows should use read-only repository access. Disable checkout credential persistence when later steps do not need authenticated Git operations. Review action updates against the upstream release or commit and rerun the workflow checks. CI should use least privilege, especially for forked changes. Security controls listed here are requirements and have not been independently audited.

## M2 implemented controls

The CLI uses a bounded configuration read before parsing. The TOML frontend rejects numeric literals that round to a zero/one boundary while representing a different real value. Endpoint composition charges a cumulative work budget, and retry states are merged to reduce memory growth. Library PMFs cannot be deserialized into unchecked private probability bounds.
