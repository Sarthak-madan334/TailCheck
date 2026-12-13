use tailcheck_dsl::parse_str;

const VALID: &str = include_str!("../../../examples/valid/r2_contracts.toml");

#[test]
fn version_two_contract_context_lowers_to_typed_models() {
    let project = parse_str(VALID).expect("schema version 2 fixture should parse");
    let workload = project.contracts.workloads.values().next().unwrap();
    let profile = workload.profile.as_ref().unwrap();
    assert_eq!(profile.schema_version, 1);
    assert_eq!(profile.request_mix.get("standard"), Some(&0.75));
    assert_eq!(profile.payload_bytes, Some(512));
    assert_eq!(
        profile.provenance,
        tailcheck_contracts::Provenance::Configured {
            source: "load test request manifest".into()
        }
    );
    let deployment = workload.deployment_context.as_ref().unwrap();
    assert_eq!(deployment.environment, "staging");
    assert_eq!(deployment.region.as_deref(), Some("us-east-1"));
    assert_eq!(deployment.cpu_cores, Some(2.0));
    assert_eq!(deployment.memory_mib, Some(4096));

    let product = project
        .contracts
        .dependencies
        .values()
        .find(|dependency| dependency.id.as_str() == "product")
        .unwrap();
    let load = product.load_assumptions.as_ref().unwrap();
    assert_eq!(load.target_rps, product.load_rps);
    assert_eq!(load.max_rps, product.load_range.max_rps);
}

#[test]
fn schema_two_requires_profile_deployment_and_load_contracts() {
    let profile_start = VALID.find("[workloads.checkout.profile]").unwrap();
    let profile_end = VALID[profile_start..]
        .find("\r\n[")
        .map(|offset| profile_start + offset + 2)
        .or_else(|| {
            VALID[profile_start..]
                .find("\n[")
                .map(|offset| profile_start + offset + 1)
        })
        .unwrap_or(VALID.len());
    let missing_profile = format!("{}{}", &VALID[..profile_start], &VALID[profile_end..]);
    let errors = parse_str(&missing_profile).unwrap_err();
    assert!(errors.iter().any(|error| error.code == "TCDSL_SCHEMA"));

    let missing_runtime = VALID.replace("runtime = \"rust-1.85\"", "runtime_missing = \"rust-1.85\"");
    assert!(parse_str(&missing_runtime).is_err());

    let missing_load = VALID.replace("target_rps = 100.0", "target_rps_missing = 100.0");
    let errors = parse_str(&missing_load).unwrap_err();
    assert!(errors.iter().any(|error| error.code == "TCDSL_PARSE"));
}

#[test]
fn rejects_unsupported_contract_versions_and_units() {
    let bad_version = VALID.replace("schema_version = 1", "schema_version = 2");
    let errors = parse_str(&bad_version).unwrap_err();
    assert!(errors.iter().any(|error| error.code == "TCC024"));

    let bad_unit = VALID.replace("unit = \"requests_per_second\"", "unit = \"rps\"");
    let errors = parse_str(&bad_unit).unwrap_err();
    assert!(errors.iter().any(|error| error.code == "TCDSL_SCHEMA"));

    let bad_provenance = VALID.replace("kind = \"configured\"", "kind = \"unknown\"");
    let errors = parse_str(&bad_provenance).unwrap_err();
    assert!(errors.iter().any(|error| error.code == "TCDSL_SCHEMA"));
}

#[test]
fn rejects_mismatched_load_evidence_and_invalid_request_mix() {
    let mismatched = VALID.replace("target_rps = 100.0", "target_rps = 101.0");
    let errors = parse_str(&mismatched).unwrap_err();
    assert!(errors.iter().any(|error| error.code == "TCC036"));

    let invalid_mix = VALID.replace("priority = 0.25", "priority = 0.5");
    let errors = parse_str(&invalid_mix).unwrap_err();
    assert!(errors.iter().any(|error| error.code == "TCC027"));

    let invalid_resources = VALID.replace("cpu_cores = 2.0", "cpu_cores = 0.0");
    let errors = parse_str(&invalid_resources).unwrap_err();
    assert!(errors.iter().any(|error| error.code == "TCC032"));

    let missing_resources = VALID
        .lines()
        .filter(|line| {
            let key = line.trim_start();
            !key.starts_with("instance_type =")
                && !key.starts_with("cpu_cores =")
                && !key.starts_with("memory_mib =")
        })
        .collect::<Vec<_>>()
        .join("\n");
    let errors = parse_str(&missing_resources).unwrap_err();
    assert!(errors.iter().any(|error| error.code == "TCC038"));

    let missing_source = VALID.replace(
        "source = \"deployment manifest\"",
        "source = \"\"",
    );
    let errors = parse_str(&missing_source).unwrap_err();
    assert!(errors.iter().any(|error| error.code == "TCC013"));
}

#[test]
fn bounds_request_mix_classes_before_per_entry_validation() {
    let entries = (0..257)
        .map(|index| format!("class_{index} = 0.0"))
        .collect::<Vec<_>>()
        .join(", ");
    let oversized = VALID.replace(
        "request_mix = { standard = 0.75, priority = 0.25 }",
        &format!("request_mix = {{ {entries} }}"),
    );
    let errors = parse_str(&oversized).unwrap_err();
    assert!(errors.iter().any(|error| error.code == "TCC037"));
}
