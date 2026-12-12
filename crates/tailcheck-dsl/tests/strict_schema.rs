use tailcheck_dsl::parse_str;

const VALID: &str = include_str!("../../../examples/valid/cart_size_loop.toml");

#[test]
fn accepts_a_valid_version_one_document() {
    assert!(parse_str(VALID).is_ok());
}

#[test]
fn rejects_missing_and_unsupported_schema_versions() {
    let missing = VALID.replacen("schema_version = 1\n", "", 1);
    assert!(parse_str(&missing).is_err());

    let unsupported = VALID.replacen("schema_version = 1", "schema_version = 2", 1);
    let errors = parse_str(&unsupported).unwrap_err();
    assert!(errors.iter().any(|error| error.code == "TCDSL_SCHEMA"));
}

#[test]
fn rejects_unknown_fields_and_wrong_field_types() {
    let unknown = VALID.replace(
        "deployment = \"demo-v1\"",
        "deployment = \"demo-v1\"\nextra = true",
    );
    assert!(
        parse_str(&unknown)
            .unwrap_err()
            .iter()
            .any(|error| error.code == "TCDSL_PARSE")
    );

    let wrong_type = VALID.replacen("schema_version = 1", "schema_version = \"1\"", 1);
    assert!(parse_str(&wrong_type).is_err());
}

#[test]
fn rejects_operation_fields_that_would_otherwise_be_ignored() {
    let input = VALID.replace(
        "kind = \"repeat\"",
        "kind = \"repeat\"\ncontract = \"product\"",
    );
    let errors = parse_str(&input).unwrap_err();
    assert!(errors.iter().any(|error| error.path.ends_with("contract")));
}

#[test]
fn rejects_count_fields_that_do_not_match_the_count_kind() {
    let input = VALID.replace(
        "probability = 0.1 }] }",
        "probability = 0.1 }], value = 7 }",
    );
    let errors = parse_str(&input).unwrap_err();
    assert!(
        errors
            .iter()
            .any(|error| error.path.ends_with("count.value"))
    );
}

#[test]
fn rejects_unknown_operation_kinds() {
    let input = VALID.replace("kind = \"repeat\"", "kind = \"dynamic_repeat\"");
    let errors = parse_str(&input).unwrap_err();
    assert!(errors.iter().any(|error| error.code == "TCDSL_UNSUPPORTED"));
}
