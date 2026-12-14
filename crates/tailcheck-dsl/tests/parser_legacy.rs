#[cfg(test)]
mod tests {
    use tailcheck_dsl::{Limits, parse_str, parse_str_with_limits};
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
    fn rejects_mass_gap_that_old_absolute_epsilon_would_accept() {
        let input = VALID.replace("0.005", "0.0049999995");
        let errors = parse_str(&input).unwrap_err();
        assert!(errors.iter().any(|error| error.code == "TCC015"));
    }
    #[test]
    fn sequence_order_multiplicity_and_round_trip_are_preserved() {
        let input = VALID
            .replace(
                "[endpoints.checkout]",
                "[dependencies.other]\nworkload=\"checkout\"\nload_rps=100.0\nload_range={min_rps=1.0,max_rps=200.0}\nresource_group=\"catalog\"\nprovenance={kind=\"synthetic\",source=\"unit fixture\"}\nmeasurement={window=\"fixture\",sample_count=0,observed_load={min_rps=1.0,max_rps=200.0}}\noutcomes=[[40,0.995,\"success\"],[250,0.005,\"success\"]]\n\n[endpoints.checkout]",
            )
            .replace(
                "[[endpoints.checkout.operations]]\nkind=\"call\"\ncontract=\"product\"",
                "[[endpoints.checkout.operations]]\nkind=\"sequential\"\n[[endpoints.checkout.operations.children]]\nkind=\"call\"\ncontract=\"other\"\n[[endpoints.checkout.operations.children]]\nkind=\"call\"\ncontract=\"product\"\n[[endpoints.checkout.operations.children]]\nkind=\"call\"\ncontract=\"product\"",
            );
        let project = parse_str(&input).unwrap();
        let root = project.graph.roots.values().next().unwrap();
        let children = match &project.graph.nodes[root].operation {
            tailcheck_ir::Operation::Sequential { children } => children,
            operation => panic!("expected sequence, got {operation:?}"),
        };
        assert_eq!(children.len(), 3);
        assert_ne!(children[1], children[2]);
        let contracts: Vec<_> = children
            .iter()
            .map(|id| match &project.graph.nodes[id].operation {
                tailcheck_ir::Operation::Call { contract } => contract.as_str(),
                operation => panic!("expected call, got {operation:?}"),
            })
            .collect();
        assert_eq!(contracts, ["other", "product", "product"]);
        assert_eq!(project.graph.dependency_uses.len(), 3);
        let encoded = toml::to_string(&project.graph).unwrap();
        let decoded: tailcheck_ir::ExecutionGraph = toml::from_str(&encoded).unwrap();
        assert_eq!(decoded, project.graph);
    }
    #[test]
    fn shared_condition_is_declared_once_and_inherited_by_branches() {
        let input = VALID
            .replace(
                "[endpoints.checkout]",
                "[conditions.region]\nprobability_yes=0.25\n\n[endpoints.checkout]",
            )
            .replace(
                "[[endpoints.checkout.operations]]\nkind=\"call\"\ncontract=\"product\"",
                "[[endpoints.checkout.operations]]\nkind=\"branch\"\ncondition=\"region\"\nyes={kind=\"call\",contract=\"product\"}\nno={kind=\"call\",contract=\"product\"}\n[[endpoints.checkout.operations]]\nkind=\"branch\"\ncondition=\"region\"\nyes={kind=\"call\",contract=\"product\"}\nno={kind=\"call\",contract=\"product\"}",
            );
        let project = parse_str(&input).unwrap();
        assert_eq!(project.graph.conditions.len(), 1);
        assert_eq!(project.graph.conditions.get("region"), Some(&0.25));
        let branches: Vec<_> = project
            .graph
            .nodes
            .values()
            .filter_map(|node| match &node.operation {
                tailcheck_ir::Operation::Branch { condition, .. } => Some(condition.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(branches, vec!["region", "region"]);
        let conflicting = input.replace(
            "condition=\"region\"\nyes=",
            "condition=\"region\"\nprobability_yes=0.75\nyes=",
        );
        assert!(parse_str(&conflicting).is_err());
    }
    #[test]
    fn unknown_operation_is_reported_as_unsupported() {
        let s = VALID.replace(r#"kind="call""#, r#"kind="dynamic_call""#);
        let e = parse_str(&s).unwrap_err();
        assert!(e.iter().any(|d| d.code == "TCDSL_UNSUPPORTED"));
    }
    #[test]
    fn byte_limit_accepts_exact_boundary_and_rejects_one_more_byte() {
        let byte_limit = Limits::default().max_bytes;
        let mut at_limit = VALID.to_owned();
        at_limit.push_str("\n#");
        at_limit.push_str(&"x".repeat(byte_limit - at_limit.len()));
        assert_eq!(at_limit.len(), byte_limit);
        assert!(parse_str(&at_limit).is_ok());

        let mut over_limit = at_limit;
        over_limit.push('x');
        let errors = parse_str(&over_limit).unwrap_err();
        assert_eq!(errors[0].code, "TCDSL_LIMIT");
        assert!(
            errors[0]
                .message
                .contains(&format!("{} bytes", byte_limit + 1))
        );
    }

    #[test]
    fn operation_node_limit_accepts_exact_graph_size_and_rejects_one_less() {
        assert!(
            parse_str_with_limits(
                VALID,
                Limits {
                    max_nodes: 1,
                    ..Limits::default()
                }
            )
            .is_ok()
        );

        let two_operations = format!(
            "{VALID}\n[[endpoints.checkout.operations]]\nkind=\"call\"\ncontract=\"product\"\n"
        );
        assert!(
            parse_str_with_limits(
                &two_operations,
                Limits {
                    max_nodes: 3,
                    ..Limits::default()
                }
            )
            .is_ok()
        );
        let errors = parse_str_with_limits(
            &two_operations,
            Limits {
                max_nodes: 2,
                ..Limits::default()
            },
        )
        .unwrap_err();
        assert!(errors.iter().any(|error| {
            error.code == "TCDSL_LIMIT" && error.message.contains("3 nodes; limit is 2")
        }));

        let many_operations = format!(
            "{VALID}\n{}",
            (0..999)
                .map(|_| "[[endpoints.checkout.operations]]\nkind=\"call\"\ncontract=\"product\"\n")
                .collect::<String>()
        );
        let errors = parse_str_with_limits(
            &many_operations,
            Limits {
                max_nodes: 1_000,
                ..Limits::default()
            },
        )
        .unwrap_err();
        assert!(errors.iter().any(|error| {
            error.code == "TCDSL_LIMIT" && error.message.contains("1001 nodes; limit is 1000")
        }));
    }

    #[test]
    fn missing_dependency_reference_fails_validation() {
        let errors =
            parse_str(&VALID.replace("contract=\"product\"", "contract=\"missing\"")).unwrap_err();
        assert!(
            errors.iter().any(|error| {
                error.code == "TCDSL_REFERENCE" && error.message.contains("missing")
            })
        );
    }

    #[test]
    fn invalid_identifiers_and_non_finite_probability_masses_are_rejected() {
        let invalid_identifier =
            VALID.replace("[dependencies.product]", "[dependencies.\"../product\"]");
        let errors = parse_str(&invalid_identifier).unwrap_err();
        assert!(errors.iter().any(|error| error.code == "TCDSL_ID"));

        let non_finite_mass = VALID.replace("0.005", "nan");
        let errors = parse_str(&non_finite_mass).unwrap_err();
        assert!(errors.iter().any(|error| error.code == "TCC014"));
    }

    #[test]
    fn nesting_limit_rejects_deep_toml_before_deserialization() {
        let deeply_nested = format!(
            "schema_version=1\nvalue={}",
            "[".repeat(129) + "0" + &"]".repeat(129)
        );
        let errors = parse_str_with_limits(
            &deeply_nested,
            Limits {
                max_nesting: 128,
                ..Limits::default()
            },
        )
        .unwrap_err();
        assert_eq!(errors[0].code, "TCDSL_LIMIT");
        assert!(errors[0].message.contains("nesting exceeds limit 128"));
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
    use tailcheck_dsl::parse_str;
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
