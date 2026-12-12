# Restricted M5 Python adapter

## Scope

Require explicit endpoint entry points. Recognize statically resolved async calls, ordered awaits, asyncio.gather, simple branches, and fixed or contract-count loops. Resolve imports conservatively and preserve source spans. Never import or execute source.

## Design

Ruff parser is candidate behind adapter; proposal notes API instability. Tree-sitter is syntax only. Dynamic dispatch, reflection, arbitrary callbacks, general FastAPI injection, unknown concurrency and unbounded loops are unsupported. Gather does not imply independence.

## Acceptance and status

Unsupported syntax must not produce PASS. Positive/negative parser fixtures and no-execution test gate M5.
