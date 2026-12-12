//! Strict TOML parser, semantic validator and lowering into the execution IR.

use serde::Deserialize;
use std::collections::BTreeMap;
use tailcheck_contracts::{
    ContractSet, DependencyContract, EndpointSlo, LoadRange, MeasurementMetadata, OutcomePoint,
    Provenance, Workload, validate_contracts,
};
use tailcheck_ir::{
    CancelPolicy, CountPoint, CountSpec, DependencyId, DependencyUse, Diagnostic, EdgeKind,
    EndpointId, ExecutionGraph, GraphEdge, Node, NodeId, Operation, Outcome, RepeatMode,
    ResourceGroupId, WeightedNode, WorkloadId, validate_graph,
};

/// Defensive parsing limits. Defaults are intentionally conservative for a local config file.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_bytes: usize,
    pub max_nesting: usize,
    pub max_nodes: usize,
    pub probability_tolerance: f64,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            max_bytes: 1_048_576,
            max_nesting: 128,
            max_nodes: 10_000,
            probability_tolerance: 1e-9,
        }
    }
}

/// Validated project ready for analysis. M1 validates only; it does not compute risk.
#[derive(Debug, Clone)]
pub struct ValidatedProject {
    pub schema_version: u32,
    pub contracts: ContractSet,
    pub graph: ExecutionGraph,
}

/// Parses TOML and returns all collected structural/semantic diagnostics on failure.
pub fn parse_str(input: &str) -> Result<ValidatedProject, Vec<Diagnostic>> {
    parse_str_with_limits(input, Limits::default())
}

/// Parses TOML with caller-controlled resource limits.
pub fn parse_str_with_limits(
    input: &str,
    limits: Limits,
) -> Result<ValidatedProject, Vec<Diagnostic>> {
    if input.len() > limits.max_bytes {
        return Err(vec![diag(
            "TCDSL_LIMIT",
            "$",
            format!(
                "input is {} bytes; limit is {}",
                input.len(),
                limits.max_bytes
            ),
        )]);
    }
    if let Some(offset) = rounded_boundary(input) {
        return Err(vec![diag(
            "TCDSL_PROBABILITY",
            "$",
            format!("numeric literal near byte {offset} rounds to zero or one"),
        )]);
    }
    if !limits.probability_tolerance.is_finite() || limits.probability_tolerance < 0.0 {
        return Err(vec![diag(
            "TCDSL_CONFIG",
            "$",
            "probability tolerance must be finite and non-negative",
        )]);
    }
    if let Err(depth) = check_nesting(input, limits.max_nesting) {
        return Err(vec![diag(
            "TCDSL_LIMIT",
            "$",
            format!(
                "TOML nesting exceeds limit {} near byte {}",
                limits.max_nesting, depth
            ),
        )]);
    }
    let raw: RawProject = match serde_path_to_error::deserialize(toml::de::Deserializer::new(input))
    {
        Ok(v) => v,
        Err(e) => {
            return Err(vec![diag(
                "TCDSL_PARSE",
                e.path().to_string(),
                e.inner().to_string(),
            )]);
        }
    };
    lower(raw, limits)
}

fn lower(raw: RawProject, limits: Limits) -> Result<ValidatedProject, Vec<Diagnostic>> {
    let mut errors = Vec::new();
    if raw.schema_version != 1 {
        errors.push(diag(
            "TCDSL_SCHEMA",
            "schema_version",
            format!(
                "unsupported schema version {}; expected 1",
                raw.schema_version
            ),
        ));
    }
    let mut workloads = BTreeMap::new();
    for (key, w) in raw.workloads {
        match WorkloadId::new(key.clone()) {
            Ok(id) => {
                workloads.insert(
                    id.clone(),
                    Workload {
                        id,
                        load_rps: w.load_rps,
                        background_rps: w.background_rps.unwrap_or(0.0),
                        deployment: w.deployment,
                        traffic_class: w.traffic_class,
                    },
                );
            }
            Err(e) => errors.push(diag("TCDSL_ID", format!("workloads.{key}"), e.to_string())),
        }
    }
    let mut groups = BTreeMap::new();
    for (key, group) in raw.resource_groups {
        match ResourceGroupId::new(key.clone()) {
            Ok(id) => {
                groups.insert(id, group.name);
            }
            Err(e) => errors.push(diag(
                "TCDSL_ID",
                format!("resource_groups.{key}"),
                e.to_string(),
            )),
        }
    }
    let mut dependencies = BTreeMap::new();
    for (key, d) in raw.dependencies {
        let id = match DependencyId::new(key.clone()) {
            Ok(v) => v,
            Err(e) => {
                errors.push(diag(
                    "TCDSL_ID",
                    format!("dependencies.{key}"),
                    e.to_string(),
                ));
                continue;
            }
        };
        let workload = match WorkloadId::new(d.workload.clone()) {
            Ok(v) => v,
            Err(e) => {
                errors.push(diag(
                    "TCDSL_ID",
                    format!("dependencies.{key}.workload"),
                    e.to_string(),
                ));
                continue;
            }
        };
        let group = match ResourceGroupId::new(d.resource_group.clone()) {
            Ok(v) => v,
            Err(e) => {
                errors.push(diag(
                    "TCDSL_ID",
                    format!("dependencies.{key}.resource_group"),
                    e.to_string(),
                ));
                continue;
            }
        };
        let provenance = match d.provenance.kind.as_str() {
            "synthetic" => Provenance::Synthetic {
                source: d.provenance.source,
            },
            "empirical" => Provenance::Empirical {
                source: d.provenance.source,
            },
            other => {
                errors.push(diag(
                    "TCDSL_SCHEMA",
                    format!("dependencies.{key}.provenance.kind"),
                    format!("unknown provenance kind {other}"),
                ));
                continue;
            }
        };
        dependencies.insert(
            id.clone(),
            DependencyContract {
                id,
                workload,
                load_rps: d.load_rps,
                load_range: LoadRange {
                    min_rps: d.load_range.min_rps,
                    max_rps: d.load_range.max_rps,
                },
                resource_group: group,
                provenance,
                measurement: MeasurementMetadata {
                    window: d.measurement.window,
                    sample_count: d.measurement.sample_count,
                    observed_load: LoadRange {
                        min_rps: d.measurement.observed_load.min_rps,
                        max_rps: d.measurement.observed_load.max_rps,
                    },
                    expires_at: d.measurement.expires_at,
                },
                outcomes: d
                    .outcomes
                    .into_iter()
                    .map(|(ms, p, o)| OutcomePoint(ms, p, o))
                    .collect(),
            },
        );
    }
    let mut endpoints = BTreeMap::new();
    let mut roots = BTreeMap::new();
    let mut nodes = BTreeMap::new();
    let mut edges = Vec::new();
    let mut dependency_uses = Vec::new();
    let mut node_count = 0usize;
    for (key, e) in raw.endpoints {
        let id = match EndpointId::new(key.clone()) {
            Ok(v) => v,
            Err(err) => {
                errors.push(diag(
                    "TCDSL_ID",
                    format!("endpoints.{key}"),
                    err.to_string(),
                ));
                continue;
            }
        };
        let workload = match WorkloadId::new(e.workload.clone()) {
            Ok(v) => v,
            Err(err) => {
                errors.push(diag(
                    "TCDSL_ID",
                    format!("endpoints.{key}.workload"),
                    err.to_string(),
                ));
                continue;
            }
        };
        endpoints.insert(
            id.clone(),
            EndpointSlo {
                workload: workload.clone(),
                deadline_ms: e.deadline_ms,
                max_miss_probability: e.max_miss_probability,
            },
        );
        if e.operations.is_empty() {
            errors.push(diag(
                "TCDSL_SEMANTIC",
                format!("endpoints.{key}.operations"),
                "endpoint must contain at least one operation",
            ));
            continue;
        }
        let mut child_roots = Vec::new();
        for (i, op) in e.operations.into_iter().enumerate() {
            if let Some(root) = lower_op(
                op,
                &id,
                &format!("{key}.op.{i}"),
                &mut node_count,
                limits,
                &mut nodes,
                &mut edges,
                &mut dependency_uses,
                &mut errors,
            ) {
                child_roots.push(root);
            }
        }
        if child_roots.len() == 1 {
            roots.insert(id, child_roots[0].clone());
        } else if !child_roots.is_empty() {
            node_count += 1;
            let root = match NodeId::new(format!("{key}.root")) {
                Ok(v) => v,
                Err(err) => {
                    errors.push(diag(
                        "TCDSL_ID",
                        format!("endpoints.{key}"),
                        err.to_string(),
                    ));
                    continue;
                }
            };
            let children = child_roots.clone();
            for (i, child) in children.iter().enumerate() {
                edges.push(GraphEdge {
                    from: root.clone(),
                    to: child.clone(),
                    kind: EdgeKind::Sequence,
                    ordinal: i as u32,
                });
            }
            nodes.insert(
                root.clone(),
                Node {
                    id: root.clone(),
                    source: None,
                    operation: Operation::Sequential { children },
                },
            );
            roots.insert(id, root);
        }
    }
    if node_count > limits.max_nodes {
        errors.push(diag(
            "TCDSL_LIMIT",
            "endpoints",
            format!(
                "operation graph has {node_count} nodes; limit is {}",
                limits.max_nodes
            ),
        ));
    }
    let contracts = ContractSet {
        workloads,
        resource_groups: groups,
        dependencies,
        endpoints,
    };
    errors.extend(validate_contracts(&contracts, limits.probability_tolerance));
    for (endpoint, slo) in &contracts.endpoints {
        let Some(root) = roots.get(endpoint) else {
            continue;
        };
        let Some(workload) = contracts.workloads.get(&slo.workload) else {
            continue;
        };
        let calls = expected_calls(root, &nodes);
        for (dependency, multiplicity) in calls {
            let Some(contract) = contracts.dependencies.get(&dependency) else {
                errors.push(diag(
                    "TCDSL_REFERENCE",
                    format!("endpoints.{endpoint}"),
                    format!("unknown dependency contract {dependency}"),
                ));
                continue;
            };
            if contract.workload != slo.workload {
                errors.push(diag(
                    "TCDSL_WORKLOAD",
                    format!("endpoints.{endpoint}"),
                    format!(
                        "dependency {} uses workload {}, endpoint uses {}",
                        contract.id, contract.workload, slo.workload
                    ),
                ));
            }
            let offered = workload.load_rps * multiplicity + workload.background_rps;
            if !offered.is_finite()
                || offered < contract.load_range.min_rps
                || offered > contract.load_range.max_rps
            {
                errors.push(diag("TCDSL_LOAD",format!("dependencies.{}.load_range",contract.id),format!("estimated offered load {offered} RPS is outside validated range [{}, {}] RPS",contract.load_range.min_rps,contract.load_range.max_rps)));
            }
        }
    }
    errors.extend(validate_graph(&ExecutionGraph {
        roots: roots.clone(),
        nodes: nodes.clone(),
        edges: edges.clone(),
        dependency_uses: dependency_uses.clone(),
    }));
    if errors.is_empty() {
        Ok(ValidatedProject {
            schema_version: raw.schema_version,
            contracts,
            graph: ExecutionGraph {
                roots,
                nodes,
                edges,
                dependency_uses,
            },
        })
    } else {
        Err(errors)
    }
}

fn expected_calls(root: &NodeId, nodes: &BTreeMap<NodeId, Node>) -> BTreeMap<DependencyId, f64> {
    let mut result = BTreeMap::new();
    let Some(node) = nodes.get(root) else {
        return result;
    };
    match &node.operation {
        Operation::Call { contract } => {
            result.insert(contract.clone(), 1.0);
        }
        Operation::Sequential { children } | Operation::ParallelAll { children } => {
            for child in children {
                add_counts(&mut result, expected_calls(child, nodes), 1.0)
            }
        }
        Operation::Repeat { count, body, .. } => {
            let factor = match count {
                CountSpec::Fixed { value } => f64::from(*value),
                CountSpec::Distribution { points } => points
                    .iter()
                    .map(|p| f64::from(p.count) * p.probability)
                    .sum(),
                CountSpec::BoundedUnknown { max, .. } => f64::from(*max),
            };
            add_counts(&mut result, expected_calls(body, nodes), factor);
        }
        Operation::Branch {
            probability_yes,
            yes,
            no,
            ..
        } => {
            add_counts(&mut result, expected_calls(yes, nodes), *probability_yes);
            add_counts(
                &mut result,
                expected_calls(no, nodes),
                1.0 - *probability_yes,
            );
        }
        Operation::Mixture { arms } => {
            for arm in arms {
                add_counts(
                    &mut result,
                    expected_calls(&arm.node, nodes),
                    arm.probability,
                )
            }
        }
        Operation::Retry {
            max_attempts, body, ..
        } => add_counts(
            &mut result,
            expected_calls(body, nodes),
            f64::from(*max_attempts),
        ),
        Operation::Timeout { body, .. } => {
            add_counts(&mut result, expected_calls(body, nodes), 1.0)
        }
        Operation::Hedge {
            primary, backup, ..
        } => {
            add_counts(&mut result, expected_calls(primary, nodes), 1.0);
            add_counts(&mut result, expected_calls(backup, nodes), 1.0);
        }
        Operation::Unknown { .. } => {}
    }
    result
}
fn add_counts(
    target: &mut BTreeMap<DependencyId, f64>,
    source: BTreeMap<DependencyId, f64>,
    factor: f64,
) {
    for (id, count) in source {
        *target.entry(id).or_insert(0.0) += count * factor;
    }
}

#[allow(clippy::too_many_arguments)]
fn lower_op(
    raw: RawOperation,
    _endpoint: &EndpointId,
    path: &str,
    count: &mut usize,
    limits: Limits,
    nodes: &mut BTreeMap<NodeId, Node>,
    edges: &mut Vec<GraphEdge>,
    uses: &mut Vec<DependencyUse>,
    errors: &mut Vec<Diagnostic>,
) -> Option<NodeId> {
    *count += 1;
    if *count > limits.max_nodes {
        return None;
    }
    let node_id = match NodeId::new(path.to_string()) {
        Ok(v) => v,
        Err(e) => {
            errors.push(diag("TCDSL_ID", path, e.to_string()));
            return None;
        }
    };
    if validate_operation_fields(&raw, path, errors) {
        return None;
    }
    macro_rules! child {
        ($raw:expr,$suffix:expr,$kind:expr,$ordinal:expr) => {{
            let child_path = format!("{path}.{}", $suffix);
            let id = lower_op(
                *$raw,
                _endpoint,
                &child_path,
                count,
                limits,
                nodes,
                edges,
                uses,
                errors,
            )?;
            edges.push(GraphEdge {
                from: node_id.clone(),
                to: id.clone(),
                kind: $kind,
                ordinal: $ordinal,
            });
            Some(id)
        }};
    }
    let fail = |msg: String, errors: &mut Vec<Diagnostic>| {
        errors.push(diag(
            if raw.kind == "unknown" {
                "TCDSL_UNSUPPORTED"
            } else {
                "TCDSL_SEMANTIC"
            },
            path,
            msg,
        ));
    };
    let op = match raw.kind.as_str() {
        "call" => {
            let Some(name) = raw.contract else {
                fail("call requires contract".into(), errors);
                return None;
            };
            let id = match DependencyId::new(name.clone()) {
                Ok(v) => v,
                Err(e) => {
                    fail(e.to_string(), errors);
                    return None;
                }
            };
            uses.push(DependencyUse {
                node: node_id.clone(),
                dependency: id.clone(),
            });
            Operation::Call { contract: id }
        }
        "sequential" | "parallel_all" => {
            let Some(children) = raw.children else {
                fail("group requires children".into(), errors);
                return None;
            };
            if children.is_empty() {
                fail("operation group cannot be empty".into(), errors);
                return None;
            }
            let mut ids = Vec::new();
            for (i, c) in children.into_iter().enumerate() {
                let boxed = Box::new(c);
                if let Some(id) = child!(
                    boxed,
                    &format!("{i}"),
                    if raw.kind == "sequential" {
                        EdgeKind::Sequence
                    } else {
                        EdgeKind::Parallel
                    },
                    i as u32
                ) {
                    ids.push(id)
                }
            }
            if raw.kind == "sequential" {
                Operation::Sequential { children: ids }
            } else {
                Operation::ParallelAll { children: ids }
            }
        }
        "repeat" => {
            let (Some(c), Some(mode), Some(body)) = (raw.count, raw.mode, raw.body) else {
                fail("repeat requires count, mode and body".into(), errors);
                return None;
            };
            let count_spec = parse_count(c, limits.probability_tolerance, path, errors)?;
            let mode = match mode.as_str() {
                "serial" => RepeatMode::Serial,
                "parallel_all" => RepeatMode::ParallelAll,
                _ => {
                    fail(format!("unsupported repeat mode {mode}"), errors);
                    return None;
                }
            };
            let body_id = child!(body, "body", EdgeKind::Repeat, 0)?;
            Operation::Repeat {
                count: count_spec,
                mode,
                body: body_id,
            }
        }
        "branch" => {
            let (Some(condition), Some(p), Some(yes), Some(no)) =
                (raw.condition, raw.probability_yes, raw.yes, raw.no)
            else {
                fail(
                    "branch requires condition, probability_yes, yes and no".into(),
                    errors,
                );
                return None;
            };
            if condition.trim().is_empty() {
                fail("branch condition must not be empty".into(), errors);
                return None;
            }
            if !probability(p) {
                fail("probability_yes must be finite and in [0,1]".into(), errors);
                return None;
            }
            let y = child!(yes, "yes", EdgeKind::BranchYes, 0)?;
            let n = child!(no, "no", EdgeKind::BranchNo, 1)?;
            Operation::Branch {
                condition,
                probability_yes: p,
                yes: y,
                no: n,
            }
        }
        "mixture" => {
            let Some(arms) = raw.arms else {
                fail("mixture requires arms".into(), errors);
                return None;
            };
            if arms.is_empty() {
                fail("mixture must have at least one arm".into(), errors);
                return None;
            }
            let mut result = Vec::new();
            let mut sum = 0.0;
            for (i, a) in arms.into_iter().enumerate() {
                if !probability(a.probability) {
                    fail(
                        "mixture probabilities must be finite and in [0,1]".into(),
                        errors,
                    );
                    continue;
                }
                sum += a.probability;
                let Some(id) = child!(
                    a.operation,
                    &format!("arm.{i}"),
                    EdgeKind::Mixture,
                    i as u32
                ) else {
                    continue;
                };
                result.push(WeightedNode {
                    probability: a.probability,
                    node: id,
                });
            }
            if (sum - 1.0).abs() > limits.probability_tolerance {
                fail(format!("mixture weights sum to {sum}; expected 1"), errors);
            }
            Operation::Mixture { arms: result }
        }
        "retry" => {
            let (Some(max), Some(backoff), Some(retryable), Some(body)) = (
                raw.max_attempts,
                raw.backoff_ms,
                raw.retryable_outcomes,
                raw.body,
            ) else {
                fail(
                    "retry requires max_attempts, backoff_ms, retryable_outcomes and body".into(),
                    errors,
                );
                return None;
            };
            if max == 0
                || retryable.is_empty()
                || retryable
                    .iter()
                    .any(|outcome| *outcome != Outcome::RetryableError)
                || raw.global_deadline_ms == Some(0)
            {
                fail(
                    "retry needs positive max_attempts and only retryable_error outcomes".into(),
                    errors,
                );
                return None;
            }
            let id = child!(body, "body", EdgeKind::Retry, 0)?;
            Operation::Retry {
                max_attempts: max,
                backoff_ms: backoff,
                retryable_outcomes: retryable,
                global_deadline_ms: raw.global_deadline_ms,
                body: id,
            }
        }
        "timeout" => {
            let (Some(deadline), Some(body), Some(cancel)) =
                (raw.deadline_ms, raw.body, raw.cancel)
            else {
                fail(
                    "timeout requires deadline_ms, body and cancel".into(),
                    errors,
                );
                return None;
            };
            if deadline == 0 {
                fail("timeout deadline must be positive".into(), errors);
                return None;
            }
            let cancel = match parse_cancel(&cancel) {
                Some(v) => v,
                None => {
                    fail("cancel must be cancel or continue".into(), errors);
                    return None;
                }
            };
            let id = child!(body, "body", EdgeKind::Timeout, 0)?;
            Operation::Timeout {
                deadline_ms: deadline,
                body: id,
                cancel,
            }
        }
        "hedge" => {
            let (Some(delay), Some(primary), Some(backup), Some(cancel)) =
                (raw.delay_ms, raw.primary, raw.backup, raw.cancel)
            else {
                fail(
                    "hedge requires delay_ms, primary, backup and cancel".into(),
                    errors,
                );
                return None;
            };
            let cancel = match parse_cancel(&cancel) {
                Some(v) => v,
                None => {
                    fail("cancel must be cancel or continue".into(), errors);
                    return None;
                }
            };
            let p = child!(primary, "primary", EdgeKind::HedgePrimary, 0)?;
            let b = child!(backup, "backup", EdgeKind::HedgeBackup, 1)?;
            Operation::Hedge {
                delay_ms: delay,
                primary: p,
                backup: b,
                cancel,
            }
        }
        "unknown" => {
            errors.push(diag(
                "TCDSL_UNSUPPORTED",
                path,
                raw.reason
                    .unwrap_or_else(|| "explicitly unsupported operation".into()),
            ));
            return None;
        }
        other => {
            errors.push(diag(
                "TCDSL_UNSUPPORTED",
                path,
                format!("unsupported operation kind {other}"),
            ));
            return None;
        }
    };
    nodes.insert(
        node_id.clone(),
        Node {
            id: node_id.clone(),
            source: None,
            operation: op,
        },
    );
    Some(node_id)
}
fn parse_cancel(s: &str) -> Option<CancelPolicy> {
    match s {
        "cancel" => Some(CancelPolicy::Cancel),
        "continue" => Some(CancelPolicy::Continue),
        _ => None,
    }
}

/// Reject fields that are valid somewhere in the DSL but have no meaning for
/// this operation. Silently ignoring them makes configuration typos dangerous.
fn validate_operation_fields(raw: &RawOperation, path: &str, errors: &mut Vec<Diagnostic>) -> bool {
    let allowed: &[&str] = match raw.kind.as_str() {
        "call" => &["contract"],
        "sequential" | "parallel_all" => &["children"],
        "repeat" => &["count", "mode", "body"],
        "branch" => &["condition", "probability_yes", "yes", "no"],
        "mixture" => &["arms"],
        "retry" => &["max_attempts", "backoff_ms", "retryable_outcomes", "global_deadline_ms", "body"],
        "timeout" => &["deadline_ms", "body", "cancel"],
        "hedge" => &["delay_ms", "primary", "backup", "cancel"],
        "unknown" => &["reason"],
        _ => return false,
    };
    let fields = [
        ("contract", raw.contract.is_some()),
        ("children", raw.children.is_some()),
        ("count", raw.count.is_some()),
        ("mode", raw.mode.is_some()),
        ("body", raw.body.is_some()),
        ("condition", raw.condition.is_some()),
        ("probability_yes", raw.probability_yes.is_some()),
        ("yes", raw.yes.is_some()),
        ("no", raw.no.is_some()),
        ("arms", raw.arms.is_some()),
        ("max_attempts", raw.max_attempts.is_some()),
        ("backoff_ms", raw.backoff_ms.is_some()),
        ("retryable_outcomes", raw.retryable_outcomes.is_some()),
        ("global_deadline_ms", raw.global_deadline_ms.is_some()),
        ("deadline_ms", raw.deadline_ms.is_some()),
        ("cancel", raw.cancel.is_some()),
        ("delay_ms", raw.delay_ms.is_some()),
        ("primary", raw.primary.is_some()),
        ("backup", raw.backup.is_some()),
        ("reason", raw.reason.is_some()),
    ];
    let mut invalid = false;
    for (field, present) in fields {
        if present && !allowed.contains(&field) {
            errors.push(diag(
                "TCDSL_SEMANTIC",
                format!("{path}.{field}"),
                format!("field {field} is not valid for operation kind {}", raw.kind),
            ));
            invalid = true;
        }
    }
    invalid
}

fn probability(p: f64) -> bool {
    p.is_finite() && (0.0..=1.0).contains(&p)
}
fn parse_count(
    raw: RawCount,
    tolerance: f64,
    path: &str,
    errors: &mut Vec<Diagnostic>,
) -> Option<CountSpec> {
    let allowed: &[&str] = match raw.kind.as_str() {
        "fixed" => &["value"],
        "distribution" => &["points"],
        "bounded_unknown" => &["min", "max"],
        _ => &[],
    };
    let fields = [
        ("value", raw.value.is_some()),
        ("points", raw.points.is_some()),
        ("min", raw.min.is_some()),
        ("max", raw.max.is_some()),
    ];
    let mut invalid = false;
    for (field, present) in fields {
        if present && !allowed.contains(&field) {
            errors.push(diag(
                "TCDSL_SEMANTIC",
                format!("{path}.count.{field}"),
                format!("field {field} is not valid for count kind {}", raw.kind),
            ));
            invalid = true;
        }
    }
    if invalid {
        return None;
    }
    match raw.kind.as_str() {
        "fixed" => raw
            .value
            .map(|value| CountSpec::Fixed { value })
            .or_else(|| {
                errors.push(diag("TCDSL_SEMANTIC", path, "fixed count requires value"));
                None
            }),
        "distribution" => {
            let points = raw.points.unwrap_or_default();
            if points.is_empty() {
                errors.push(diag(
                    "TCDSL_SEMANTIC",
                    path,
                    "count distribution needs points",
                ));
                return None;
            }
            let mut sum = 0.0;
            for p in &points {
                if !probability(p.probability) {
                    errors.push(diag(
                        "TCDSL_PROBABILITY",
                        path,
                        "count probabilities must be finite and in [0,1]",
                    ));
                }
                sum += p.probability;
            }
            if (sum - 1.0).abs() > tolerance {
                errors.push(diag(
                    "TCDSL_PROBABILITY",
                    path,
                    format!("count probabilities sum to {sum}; expected 1"),
                ));
            }
            Some(CountSpec::Distribution {
                points: points
                    .into_iter()
                    .map(|p| CountPoint {
                        count: p.count,
                        probability: p.probability,
                    })
                    .collect(),
            })
        }
        "bounded_unknown" => match (raw.min, raw.max) {
            (Some(min), Some(max)) if min <= max => Some(CountSpec::BoundedUnknown { min, max }),
            _ => {
                errors.push(diag(
                    "TCDSL_SEMANTIC",
                    path,
                    "bounded_unknown count requires min <= max",
                ));
                None
            }
        },
        _ => {
            errors.push(diag(
                "TCDSL_UNSUPPORTED",
                path,
                format!("unsupported count kind {}", raw.kind),
            ));
            None
        }
    }
}
// serde's f64 conversion loses the distinction between an exact zero/one and
// an interior decimal rounded to that boundary. Reject the latter before lowering.
fn rounded_boundary(input: &str) -> Option<usize> {
    let bytes = input.as_bytes();
    let mut i = 0;
    let mut quote: Option<(u8, usize)> = None;
    let mut comment = false;
    while i < bytes.len() {
        let b = bytes[i];
        if comment {
            if b == b'\n' {
                comment = false;
            }
            i += 1;
            continue;
        }
        if let Some((q, width)) = quote {
            if q == b'"' && b == b'\\' {
                i = (i + 2).min(bytes.len());
                continue;
            }
            if width == 3 && bytes.get(i..i + 3) == Some(&[q, q, q][..]) {
                quote = None;
                i += 3;
                continue;
            }
            if width == 1 && b == q {
                quote = None;
            }
            i += 1;
            continue;
        }
        if b == b'#' {
            comment = true;
            i += 1;
            continue;
        }
        if b == b'"' || b == b'\'' {
            let width = if bytes.get(i..i + 3) == Some(&[b, b, b][..]) {
                3
            } else {
                1
            };
            quote = Some((b, width));
            i += width;
            continue;
        }
        let start = i;
        let first_digit = if b == b'+' || b == b'-' { i + 1 } else { i };
        if bytes.get(first_digit).is_some_and(u8::is_ascii_digit) {
            i = first_digit + 1;
            while bytes.get(i).is_some_and(|c| {
                c.is_ascii_digit() || matches!(*c, b'_' | b'.' | b'e' | b'E' | b'+' | b'-')
            }) {
                i += 1;
            }
            let literal = &input[start..i];
            let cleaned = literal.replace('_', "");
            if (literal.contains('.') || literal.contains('e') || literal.contains('E'))
                && cleaned
                    .parse::<f64>()
                    .is_ok_and(|p| (p == 0.0 || p == 1.0) && !exact_boundary(&cleaned, p))
            {
                return Some(start);
            }
            continue;
        }
        i += 1;
    }
    None
}

fn exact_boundary(literal: &str, value: f64) -> bool {
    let unsigned = literal.trim_start_matches(['+', '-']);
    let (mantissa, exponent) = unsigned.split_once(['e', 'E']).unwrap_or((unsigned, "0"));
    let Ok(exponent) = exponent.parse::<i64>() else {
        return false;
    };
    let fractional = mantissa.split_once('.').map_or(0, |(_, part)| part.len());
    let digits: String = mantissa.chars().filter(|c| *c != '.').collect();
    if value == 0.0 {
        return digits.bytes().all(|b| b == b'0');
    }
    if literal.starts_with('-') {
        return false;
    }
    let Some(one) = digits.bytes().position(|b| b == b'1') else {
        return false;
    };
    digits
        .bytes()
        .enumerate()
        .all(|(i, b)| b == if i == one { b'1' } else { b'0' })
        && (digits.len() - one - 1) as i64 == fractional as i64 - exponent
}

fn check_nesting(input: &str, max: usize) -> Result<(), usize> {
    let bytes = input.as_bytes();
    let mut i = 0usize;
    let mut depth = 0usize;
    let mut quote: Option<(u8, usize)> = None;
    let mut comment = false;
    while i < bytes.len() {
        let b = bytes[i];
        if comment {
            if b == 10 {
                comment = false
            }
            i += 1;
            continue;
        }
        if let Some((q, width)) = quote {
            if q == 34 && b == 92 {
                i = (i + 2).min(bytes.len());
                continue;
            }
            if width == 3
                && i + 2 < bytes.len()
                && bytes[i] == q
                && bytes[i + 1] == q
                && bytes[i + 2] == q
            {
                quote = None;
                i += 3;
                continue;
            }
            if width == 1 && b == q {
                quote = None
            }
            i += 1;
            continue;
        }
        match b {
            35 => comment = true,
            34 | 39 => {
                let width = if i + 2 < bytes.len() && bytes[i + 1] == b && bytes[i + 2] == b {
                    3
                } else {
                    1
                };
                quote = Some((b, width));
                i += width;
                continue;
            }
            91 | 123 => {
                depth += 1;
                if depth > max {
                    return Err(i);
                }
            }
            93 | 125 => depth = depth.saturating_sub(1),
            _ => {}
        }
        i += 1
    }
    Ok(())
}
fn diag(code: &str, path: impl Into<String>, message: impl Into<String>) -> Diagnostic {
    Diagnostic {
        code: code.into(),
        path: path.into(),
        message: message.into(),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProject {
    schema_version: u32,
    workloads: BTreeMap<String, RawWorkload>,
    resource_groups: BTreeMap<String, RawResourceGroup>,
    dependencies: BTreeMap<String, RawDependency>,
    endpoints: BTreeMap<String, RawEndpoint>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawWorkload {
    load_rps: f64,
    #[serde(default)]
    background_rps: Option<f64>,
    deployment: String,
    traffic_class: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawResourceGroup {
    name: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRange {
    min_rps: f64,
    max_rps: f64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProvenance {
    kind: String,
    source: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMeasurement {
    window: String,
    sample_count: u64,
    observed_load: RawRange,
    #[serde(default)]
    expires_at: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDependency {
    workload: String,
    load_rps: f64,
    load_range: RawRange,
    resource_group: String,
    provenance: RawProvenance,
    measurement: RawMeasurement,
    outcomes: Vec<(u64, f64, Outcome)>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawEndpoint {
    workload: String,
    deadline_ms: u64,
    max_miss_probability: f64,
    operations: Vec<RawOperation>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCount {
    kind: String,
    #[serde(default)]
    value: Option<u32>,
    #[serde(default)]
    points: Option<Vec<RawCountPoint>>,
    #[serde(default)]
    min: Option<u32>,
    #[serde(default)]
    max: Option<u32>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCountPoint {
    count: u32,
    probability: f64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawArm {
    probability: f64,
    operation: Box<RawOperation>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawOperation {
    kind: String,
    #[serde(default)]
    contract: Option<String>,
    #[serde(default)]
    children: Option<Vec<RawOperation>>,
    #[serde(default)]
    count: Option<RawCount>,
    #[serde(default)]
    mode: Option<String>,
    #[serde(default)]
    body: Option<Box<RawOperation>>,
    #[serde(default)]
    condition: Option<String>,
    #[serde(default)]
    probability_yes: Option<f64>,
    #[serde(default)]
    yes: Option<Box<RawOperation>>,
    #[serde(default)]
    no: Option<Box<RawOperation>>,
    #[serde(default)]
    arms: Option<Vec<RawArm>>,
    #[serde(default)]
    max_attempts: Option<u32>,
    #[serde(default)]
    backoff_ms: Option<u64>,
    #[serde(default)]
    retryable_outcomes: Option<Vec<Outcome>>,
    #[serde(default)]
    global_deadline_ms: Option<u64>,
    #[serde(default)]
    deadline_ms: Option<u64>,
    #[serde(default)]
    cancel: Option<String>,
    #[serde(default)]
    delay_ms: Option<u64>,
    #[serde(default)]
    primary: Option<Box<RawOperation>>,
    #[serde(default)]
    backup: Option<Box<RawOperation>>,
    #[serde(default)]
    reason: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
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
        assert!(rounded_boundary("# 1e-400\nsource=\"1e-400\"\n").is_none());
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
    use super::*;
    #[test]
    fn fan_out_load_must_fit_dependency_evidence_range() {
