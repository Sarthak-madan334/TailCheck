//! Strict TOML parser, semantic validator and lowering into the execution IR.

use serde::Deserialize;
use std::collections::BTreeMap;
use tailcheck_contracts::{
    ContractSet, DependencyContract, DeploymentContext, EndpointSlo, LoadAssumptions, LoadRange,
    LoadUnit, MeasurementMetadata, OutcomePoint, Provenance, SlowdownState, Workload,
    WorkloadProfile, has_normalized_probability_mass, validate_contracts,
};
use tailcheck_ir::{
    CancelPolicy, CountPoint, CountSpec, DependencyId, DependencyUse, Diagnostic, EdgeKind,
    EndpointId, ExecutionGraph, GraphEdge, Node, NodeId, Operation, Outcome, RepeatMode,
    ResourceGroupId, WeightedNode, WorkloadId, validate_graph,
};

mod safeguards;
use safeguards::{check_nesting, rounded_boundary};

/// Defensive parsing limits. Defaults are intentionally conservative for a local config file.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub max_bytes: usize,
    pub max_nesting: usize,
    pub max_nodes: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            max_bytes: 1_048_576,
            max_nesting: 128,
            max_nodes: 10_000,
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
    let schema_version = raw.schema_version;
    if !matches!(schema_version, 1 | 2) {
        errors.push(diag(
            "TCDSL_SCHEMA",
            "schema_version",
            format!("unsupported schema version {schema_version}; supported versions are 1 and 2"),
        ));
    }
    let mut conditions = BTreeMap::new();
    for (name, declaration) in raw.conditions {
        let name = name.trim().to_owned();
        if name.is_empty() || !probability(declaration.probability_yes) {
            errors.push(diag(
                "TCDSL_CONDITION",
                format!("conditions.{name}"),
                "condition name must be non-empty and probability_yes must be finite and in [0,1]",
            ));
        } else if conditions
            .insert(name.clone(), declaration.probability_yes)
            .is_some()
        {
            errors.push(diag(
                "TCDSL_CONDITION",
                format!("conditions.{name}"),
                "condition names must be unique after trimming whitespace",
            ));
        }
    }
    let mut workloads = BTreeMap::new();
    for (key, w) in raw.workloads {
        match WorkloadId::new(key.clone()) {
            Ok(id) => {
                let profile = w.profile.map(|profile| WorkloadProfile {
                    schema_version: profile.schema_version,
                    request_mix: profile.request_mix,
                    payload_bytes: profile.payload_bytes,
                    data_shape: profile.data_shape,
                    provenance: lower_provenance(
                        profile.provenance,
                        &format!("workloads.{key}.profile.provenance"),
                        &mut errors,
                    )
                    .unwrap_or(Provenance::Manual {
                        source: String::new(),
                    }),
                });
                let deployment_context = w.deployment_context.map(|context| DeploymentContext {
                    schema_version: context.schema_version,
                    environment: context.environment,
                    region: context.region,
                    runtime: context.runtime,
                    instance_type: context.instance_type,
                    cpu_cores: context.cpu_cores,
                    memory_mib: context.memory_mib,
                    config_fingerprint: context.config_fingerprint,
                    provenance: lower_provenance(
                        context.provenance,
                        &format!("workloads.{key}.deployment_context.provenance"),
                        &mut errors,
                    )
                    .unwrap_or(Provenance::Manual {
                        source: String::new(),
                    }),
                });
                if schema_version == 2 {
                    if profile.is_none() {
                        errors.push(diag(
                            "TCDSL_SCHEMA",
                            format!("workloads.{key}.profile"),
                            "schema version 2 requires a workload profile",
                        ));
                    }
                    if deployment_context.is_none() {
                        errors.push(diag(
                            "TCDSL_SCHEMA",
                            format!("workloads.{key}.deployment_context"),
                            "schema version 2 requires deployment context",
                        ));
                    }
                }
                workloads.insert(
                    id.clone(),
                    Workload {
                        id,
                        load_rps: w.load_rps,
                        background_rps: w.background_rps.unwrap_or(0.0),
                        deployment: w.deployment,
                        traffic_class: w.traffic_class,
                        profile,
                        deployment_context,
                    },
                );
            }
            Err(e) => errors.push(diag("TCDSL_ID", format!("workloads.{key}"), e.to_string())),
        }
    }
    let mut groups = BTreeMap::new();
    let mut group_slowdown_states = BTreeMap::new();
    let mut group_conditional_independence = BTreeMap::new();
    for (key, group) in raw.resource_groups {
        match ResourceGroupId::new(key.clone()) {
            Ok(id) => {
                groups.insert(id, group.name);
                group_conditional_independence.insert(key.clone(), group.conditional_independence);
                let states = group.states.map(|states| {
                    states
                        .into_iter()
                        .map(|state| SlowdownState {
                            id: state.id,
                            probability_min: state.probability_min,
                            probability_max: state.probability_max,
                        })
                        .collect::<Vec<_>>()
                });
                group_slowdown_states.insert(key, states);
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
        let mut additional_resource_groups = Vec::new();
        for group_name in d.additional_resource_groups.iter().flatten() {
            match ResourceGroupId::new(group_name.clone()) {
                Ok(additional) if additional != group => {
                    additional_resource_groups.push(additional);
                }
                Ok(_) => errors.push(diag(
                    "TCDSL_SCHEMA",
                    format!("dependencies.{key}.additional_resource_groups"),
                    "the primary resource_group must not be repeated",
                )),
                Err(error) => errors.push(diag(
                    "TCDSL_ID",
                    format!("dependencies.{key}.additional_resource_groups"),
                    error.to_string(),
                )),
            }
        }
        additional_resource_groups.sort();
        additional_resource_groups.dedup();
        let Some(provenance) = lower_provenance(
            d.provenance,
            &format!("dependencies.{key}.provenance"),
            &mut errors,
        ) else {
            continue;
        };
        let load_assumptions = d.load_assumptions.map(|load| {
            let unit = match load.unit.as_str() {
                "requests_per_second" => LoadUnit::RequestsPerSecond,
                other => {
                    errors.push(diag(
                        "TCDSL_SCHEMA",
                        format!("dependencies.{key}.load_assumptions.unit"),
                        format!("unsupported load unit {other}"),
                    ));
                    LoadUnit::RequestsPerSecond
                }
            };
            let provenance = lower_provenance(
                load.provenance,
                &format!("dependencies.{key}.load_assumptions.provenance"),
                &mut errors,
            )
            .unwrap_or(Provenance::Manual {
                source: String::new(),
            });
            LoadAssumptions {
                schema_version: load.schema_version,
                unit,
                target_rps: load.target_rps,
                min_rps: load.min_rps,
                max_rps: load.max_rps,
                provenance,
            }
        });
        if schema_version == 2 && load_assumptions.is_none() {
            errors.push(diag(
                "TCDSL_SCHEMA",
                format!("dependencies.{key}.load_assumptions"),
                "schema version 2 requires a versioned load contract",
            ));
        }
        let slowdown_states = group_slowdown_states
            .get(d.resource_group.as_str())
            .cloned()
            .flatten();
        let additional_slowdown_states = additional_resource_groups
            .iter()
            .filter_map(|group| {
                group_slowdown_states
                    .get(group.as_str())
                    .cloned()
                    .flatten()
                    .map(|states| (group.clone(), states))
            })
            .collect::<BTreeMap<_, _>>();
        let conditional_independence = std::iter::once(&d.resource_group)
            .chain(d.additional_resource_groups.iter().flatten())
            .all(|group| {
                group_conditional_independence
                    .get(group.as_str())
                    .copied()
                    .unwrap_or(false)
            });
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
                load_assumptions,
                resource_group: group,
                additional_resource_groups,
                slowdown_states,
                additional_slowdown_states,
                conditional_independence,
                conditional_outcomes: d
                    .conditional_outcomes
                    .into_iter()
                    .map(|(state, outcomes)| {
                        (
                            state,
                            outcomes
                                .into_iter()
                                .map(|(ms, p, outcome)| OutcomePoint(ms, p, outcome))
                                .collect(),
                        )
                    })
                    .collect(),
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
                &mut conditions,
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
    errors.extend(validate_contracts(&contracts));
    for (endpoint, slo) in &contracts.endpoints {
        let Some(root) = roots.get(endpoint) else {
            continue;
        };
        let Some(workload) = contracts.workloads.get(&slo.workload) else {
            continue;
        };
        let calls = expected_calls(root, &nodes, &conditions);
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
        conditions: conditions.clone(),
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
                conditions,
                edges,
                dependency_uses,
            },
        })
    } else {
        Err(errors)
    }
}

fn expected_calls(
    root: &NodeId,
    nodes: &BTreeMap<NodeId, Node>,
    conditions: &BTreeMap<String, f64>,
) -> BTreeMap<DependencyId, f64> {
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
                add_counts(&mut result, expected_calls(child, nodes, conditions), 1.0)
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
            add_counts(&mut result, expected_calls(body, nodes, conditions), factor);
        }
        Operation::Branch { condition, yes, no } => {
            let probability_yes = conditions.get(condition).copied().unwrap_or(0.0);
            add_counts(
                &mut result,
                expected_calls(yes, nodes, conditions),
                probability_yes,
            );
            add_counts(
                &mut result,
                expected_calls(no, nodes, conditions),
                1.0 - probability_yes,
            );
        }
        Operation::Mixture { arms } => {
            for arm in arms {
                add_counts(
                    &mut result,
                    expected_calls(&arm.node, nodes, conditions),
                    arm.probability,
                )
            }
        }
        Operation::Retry {
            max_attempts, body, ..
        } => add_counts(
            &mut result,
            expected_calls(body, nodes, conditions),
            f64::from(*max_attempts),
        ),
        Operation::Timeout { body, .. } => {
            add_counts(&mut result, expected_calls(body, nodes, conditions), 1.0)
        }
        Operation::Hedge {
            primary, backup, ..
        } => {
            add_counts(&mut result, expected_calls(primary, nodes, conditions), 1.0);
            add_counts(&mut result, expected_calls(backup, nodes, conditions), 1.0);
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
    conditions: &mut BTreeMap<String, f64>,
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
                conditions,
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
            let count_spec = parse_count(c, path, errors)?;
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
            let (Some(condition), Some(yes), Some(no)) = (raw.condition, raw.yes, raw.no) else {
                fail(
                    "branch requires condition, yes and no; declare probability_yes on the condition or branch".into(),
                    errors,
                );
                return None;
            };
            let condition = condition.trim().to_owned();
            if condition.is_empty() {
                fail("branch condition must not be empty".into(), errors);
                return None;
            }
            let p = match raw.probability_yes {
                Some(p) if probability(p) => match conditions.get(&condition) {
                    Some(declared) if *declared != p => {
                        fail(
                            format!(
                                "branch probability_yes {p} conflicts with shared condition probability {declared}"
                            ),
                            errors,
                        );
                        return None;
                    }
                    Some(declared) => *declared,
                    None => {
                        conditions.insert(condition.clone(), p);
                        p
                    }
                },
                Some(_) => {
                    fail("probability_yes must be finite and in [0,1]".into(), errors);
                    return None;
                }
                None => match conditions.get(&condition) {
                    Some(p) => *p,
                    None => {
                        fail(
                            "branch condition has no probability_yes declaration".into(),
                            errors,
                        );
                        return None;
                    }
                },
            };
            if !probability(p) {
                fail("probability_yes must be finite and in [0,1]".into(), errors);
                return None;
            }
            let y = child!(yes, "yes", EdgeKind::BranchYes, 0)?;
            let n = child!(no, "no", EdgeKind::BranchNo, 1)?;
            Operation::Branch {
                condition,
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
            let weights: Vec<_> = arms.iter().map(|arm| arm.probability).collect();
            let weights_valid = weights.iter().all(|weight| probability(*weight));
            if weights_valid && !has_normalized_probability_mass(weights.iter().copied()) {
                let sum: f64 = weights.iter().sum();
                fail(
                    format!(
                        "mixture weights sum to {sum}; expected 1 within adjacent-float rounding bounds"
                    ),
                    errors,
                );
            }
            let mut result = Vec::new();
            for (i, a) in arms.into_iter().enumerate() {
                if !probability(a.probability) {
                    fail(
                        "mixture probabilities must be finite and in [0,1]".into(),
                        errors,
                    );
                    continue;
                }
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
fn lower_provenance(
    raw: RawProvenance,
    path: &str,
    errors: &mut Vec<Diagnostic>,
) -> Option<Provenance> {
    let source = raw.source;
    match raw.kind.as_str() {
        "synthetic" => Some(Provenance::Synthetic { source }),
        "empirical" => Some(Provenance::Empirical { source }),
        "measured" => Some(Provenance::Measured { source }),
        "configured" => Some(Provenance::Configured { source }),
        "inferred" => Some(Provenance::Inferred { source }),
        "manual" => Some(Provenance::Manual { source }),
        other => {
            errors.push(diag(
                "TCDSL_SCHEMA",
                format!("{path}.kind"),
                format!("unknown provenance kind {other}"),
            ));
            None
        }
    }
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
        "retry" => &[
            "max_attempts",
            "backoff_ms",
            "retryable_outcomes",
            "global_deadline_ms",
            "body",
        ],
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
fn parse_count(raw: RawCount, path: &str, errors: &mut Vec<Diagnostic>) -> Option<CountSpec> {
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
            let probabilities: Vec<_> = points.iter().map(|point| point.probability).collect();
            let probabilities_valid = probabilities.iter().all(|p| probability(*p));
            for p in &points {
                if !probability(p.probability) {
                    errors.push(diag(
                        "TCDSL_PROBABILITY",
                        path,
                        "count probabilities must be finite and in [0,1]",
                    ));
                }
            }
            if probabilities_valid
                && !has_normalized_probability_mass(probabilities.iter().copied())
            {
                let sum: f64 = probabilities.iter().sum();
                errors.push(diag(
                    "TCDSL_PROBABILITY",
                    path,
                    format!("count probabilities sum to {sum}; expected 1 within adjacent-float rounding bounds"),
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
    #[serde(default)]
    conditions: BTreeMap<String, RawCondition>,
    workloads: BTreeMap<String, RawWorkload>,
    resource_groups: BTreeMap<String, RawResourceGroup>,
    dependencies: BTreeMap<String, RawDependency>,
    endpoints: BTreeMap<String, RawEndpoint>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCondition {
    probability_yes: f64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawWorkload {
    load_rps: f64,
    #[serde(default)]
    background_rps: Option<f64>,
    deployment: String,
    traffic_class: String,
    #[serde(default)]
    profile: Option<RawWorkloadProfile>,
    #[serde(default)]
    deployment_context: Option<RawDeploymentContext>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawWorkloadProfile {
    schema_version: u32,
    #[serde(default)]
    request_mix: BTreeMap<String, f64>,
    #[serde(default)]
    payload_bytes: Option<u64>,
    #[serde(default)]
    data_shape: Option<String>,
    provenance: RawProvenance,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDeploymentContext {
    schema_version: u32,
    environment: String,
    #[serde(default)]
    region: Option<String>,
    runtime: String,
    #[serde(default)]
    instance_type: Option<String>,
    #[serde(default)]
    cpu_cores: Option<f64>,
    #[serde(default)]
    memory_mib: Option<u64>,
    #[serde(default)]
    config_fingerprint: Option<String>,
    provenance: RawProvenance,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawResourceGroup {
    name: String,
    #[serde(default)]
    conditional_independence: bool,
    #[serde(default)]
    states: Option<Vec<RawSlowdownState>>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSlowdownState {
    id: String,
    probability_min: f64,
    probability_max: f64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRange {
    min_rps: f64,
    max_rps: f64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLoadAssumptions {
    schema_version: u32,
    unit: String,
    target_rps: f64,
    min_rps: f64,
    max_rps: f64,
    provenance: RawProvenance,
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
    #[serde(default)]
    additional_resource_groups: Option<Vec<String>>,
    provenance: RawProvenance,
    #[serde(default)]
    load_assumptions: Option<RawLoadAssumptions>,
    measurement: RawMeasurement,
    outcomes: Vec<(u64, f64, Outcome)>,
    #[serde(default)]
    conditional_outcomes: BTreeMap<String, Vec<(u64, f64, Outcome)>>,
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
