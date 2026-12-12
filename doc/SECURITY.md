# Threat model and controls

## Scope

Untrusted repos, malformed TOML, parser/LP exhaustion, traversal, symlink escape, malicious Git config, shell injection, telemetry privacy and dependency supply chain.

## Design

Never execute source. Git fixed argv, sanitized environment, timeout/output cap. Canonicalize paths; bound bytes, depth, nodes, PMF support, states and runtime; fail closed. Redact secrets; avoid raw trace export. Fuzz parsers and audit dependencies.

## Acceptance and status

Controls are requirements, not an audit claim. Establish private vulnerability reporting before release.
