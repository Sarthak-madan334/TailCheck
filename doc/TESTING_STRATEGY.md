# M1 testing strategy

M1 includes unit tests for identifiers and graph cycles, probability normalization, DSL lowering and strict schema behavior, and CLI initialization. Integration fixtures cover the supported operation patterns and invalid configurations. Property tests exercise identifier serialization and path-like identifier rejection. CI runs format, compile, lint, test, and documentation checks across three operating systems.

These tests are authored but have not run in the current environment because the Rust toolchain is missing. Their presence is not evidence of passing results. The required verification procedure is recorded in [M1 implementation report](M1_IMPLEMENTATION_REPORT.md).
