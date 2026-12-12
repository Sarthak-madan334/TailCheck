#[cfg(test)]
mod tests {
    use tailcheck_dsl::{parse_str, parse_str_with_limits, Limits};
    const VALID: &str = r#"schema_version=1
[workloads.checkout]
load_rps=100.0
background_rps=0.0
deployment="demo"
traffic_class="checkout"
[resource_groups.catalog]
name="catalog db"
[dependencies.product]
workload="checkout"
load_rps=100.0
load_range={min_rps=1.0,max_rps=200.0}
resource_group="catalog"
provenance={kind="synthetic",source="unit fixture"}
measurement={window="fixture",sample_count=0,observed_load={min_rps=1.0,max_rps=200.0}}
outcomes=[[40,0.995,"success"],[250,0.005,"success"]]
[endpoints.checkout]
workload="checkout"
deadline_ms=200
max_miss_probability=0.01
[[endpoints.checkout.operations]]
kind="call"
contract="product"
"#;
    #[test]
    fn valid_input_lowers_to_typed_graph() {
        let p = parse_str(VALID).unwrap();
        assert_eq!(p.graph.nodes.len(), 1);
        assert_eq!(p.graph.dependency_uses.len(), 1);
    }
    #[test]
    fn unknown_operation_is_reported_as_unsupported() {
        let s = VALID.replace(r#"kind="call""#, r#"kind="dynamic_call""#);
        let e = parse_str(&s).unwrap_err();
        assert!(e.iter().any(|d| d.code == "TCDSL_UNSUPPORTED"));
    }
    #[test]
    fn rejects_oversized_or_deep_input() {
        let e = parse_str_with_limits(
            VALID,
            Limits {
                max_bytes: 10,
                ..Limits::default()
            },
        )
        .unwrap_err();
        assert_eq!(e[0].code, "TCDSL_LIMIT");
    }
    #[test]
    fn strict_schema_reports_unknown_fields() {
        let e = parse_str(&VALID.replace("load_rps=100.0", "load_rps=100.0\nextra=1")).unwrap_err();
        assert!(e.iter().any(|d| d.code == "TCDSL_PARSE"));
    }
    #[test]
    fn rejects_probability_rounded_to_zero_or_one() {
        for value in ["1e-400", "1e-4_00", "0.99999999999999999"] {
            let input = VALID.replace("0.005", value);
            assert!(
                parse_str(&input)
                    .unwrap_err()
                    .iter()
                    .any(|d| d.code == "TCDSL_PROBABILITY")
            );
        }
        assert!(parse_str(&VALID.replace("0.005", "0.0").replace("0.995", "1.0")).is_ok());

    }
    #[test]
    fn retry_rejects_terminal_or_cancelled_trigger() {
        let input = include_str!("../../../examples/valid/retries.toml");
        for invalid in ["terminal_error", "cancelled", "timeout"] {
            let changed = input.replace("retryable_error", invalid);
            assert!(parse_str(&changed).is_err());
        }
    }
}

#[cfg(test)]
mod load_tests {
    use tailcheck_dsl::{parse_str, parse_str_with_limits, Limits};
    #[test]
    fn fan_out_load_must_fit_dependency_evidence_range() {
        let input = include_str!("../../../examples/valid/retries.toml")
            .replace("max_rps = 100000.0", "max_rps = 150.0");
        let errors = parse_str(&input).unwrap_err();
        assert!(errors.iter().any(|d| d.code == "TCDSL_LOAD"));
    }
    #[test]
    fn reject_empty_branch_condition_and_zero_retry_deadline() {
        let branch = include_str!("../../../examples/valid/conditional_branch.toml")
            .replace("condition = \"cart_has_coupon\"", "condition = \" \"");
        assert!(parse_str(&branch).is_err());
        let retry = include_str!("../../../examples/valid/retries.toml")
            .replace("global_deadline_ms = 180", "global_deadline_ms = 0");
        assert!(parse_str(&retry).is_err());
    }
}
