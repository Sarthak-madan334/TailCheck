# TailCheck

TailCheck is a Rust workspace for validating load-scoped performance contracts and execution models before later analysis stages.

**M1 status:** implementation draft present; build and tests have not been run because the current environment has no Rust toolchain. See [M1 implementation report](doc/M1_IMPLEMENTATION_REPORT.md).

M1 supports versioned TOML input, typed execution IR, dependency outcome contracts tied to load ranges, structural validation, and `init` / `validate` commands. Validation is not SLO proof: M1 does not calculate latency risk or pass/fail an SLO.

```sh
cargo run -p tailcheck-cli -- --help
cargo run -p tailcheck-cli -- init
cargo run -p tailcheck-cli -- validate --config tailcheck.toml
```

See the [documentation index](doc/INDEX.md) for design and implementation documents. M1 scope is limited to schema and structure; probability composition, dependence bounds, Git comparison, simulation, telemetry, and repair remain later phases.
