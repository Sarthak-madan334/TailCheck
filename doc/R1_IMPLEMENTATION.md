# R1: versioned TOML and typed IR validation

The DSL accepts `schema_version = 1`. The version is required and must be an
integer; any other version is rejected. Root tables are `workloads`,
`resource_groups`, `dependencies`, and `endpoints`. Unknown keys and values of
the wrong TOML type are errors.

Operation tables use `kind` plus only the fields documented for that kind in
`DSL_SPECIFICATION.md`. A field from another operation is rejected instead of
being silently ignored. The same rule applies to the `value`, `points`, `min`,
and `max` fields of `repeat.count`. The parser lowers accepted operations to
the typed execution graph before validation returns a project.

The parser tests cover accepted version-one input, missing and unsupported
versions, unknown keys, incorrect TOML types, unsupported operation kinds, and
irrelevant operation/count fields. Input byte, nesting, and graph-node limits
bound parser resource use.
