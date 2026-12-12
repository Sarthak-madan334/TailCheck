# Restricted M5 Python adapter

## Scope

Require explicit endpoint entry points. Recognize statically resolved async calls, ordered awaits, asyncio.gather, simple branches, and fixed or contract-count loops. Resolve imports conservatively and preserve source spans. Never import or execute source.

## Design

Ruff parser is candidate behind adapter; proposal notes API instability. Tree-sitter is syntax only. Dynamic dispatch, reflection, arbitrary callbacks, general FastAPI injection, unknown concurrency and unbounded loops are unsupported. Gather does not imply independence.

## Acceptance and status

Unsupported syntax must not produce PASS. Positive/negative parser fixtures and no-execution test gate M5.


## Parsing model

The planned frontend reads Python syntax without importing or running the application. It should recognize only explicitly supported constructs and lower them into the same operation IR as TOML. Every lowered node should retain a source span so findings can point back to the source file.

## Supported constructs and abstention

Initial candidates include explicit endpoint functions, statically resolved asynchronous calls, ordered awaits, simple branches, bounded loops, and known all-of concurrency calls. Dynamic dispatch, reflection, arbitrary callbacks, framework injection, and unknown concurrency should remain unsupported until semantics can be established.

## Safety and testing

Treat source as untrusted. Parser limits, recursion limits, file-size caps, and path controls are required. Tests should prove the parser never imports or executes analyzed code and should include positive, negative, and ambiguous-resolution fixtures. This frontend is planned for a later milestone.
