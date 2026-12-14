use std::{fs, path::Path};
#[test]
fn all_valid_examples_parse() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/valid");
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let input = fs::read_to_string(&path).unwrap();
        assert!(
            tailcheck_dsl::parse_str(&input).is_ok(),
            "{}",
            path.display()
        );
    }
}
#[test]
fn invalid_examples_are_rejected_with_diagnostics() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/invalid");
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        let input = fs::read_to_string(&path).unwrap();
        assert!(
            tailcheck_dsl::parse_str(&input).is_err(),
            "{}",
            path.display()
        );
    }
}

#[test]
fn slowdown_model_rejects_a_conditional_marginal_mismatch() {
    let input = include_str!("../../../examples/invalid/resource_group_marginal_mismatch.toml");
    let diagnostics = tailcheck_dsl::parse_str(input).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "TCC047")
    );
}

#[test]
fn multi_group_model_rejects_an_incompatible_declared_marginal() {
    let input = include_str!("../../../examples/valid/multi_resource_group_dependency.toml");
    let incompatible = input.replace(
        "outcomes = [[30, 0.98, \"success\"], [250, 0.02, \"success\"]]",
        "outcomes = [[30, 0.99, \"success\"], [250, 0.01, \"success\"]]",
    );
    assert_ne!(
        input, incompatible,
        "fixture edit must match the baseline row"
    );
    let diagnostics = tailcheck_dsl::parse_str(&incompatible).unwrap_err();
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "TCC047")
    );
}
