//! Load-scoped SLO, workload and dependency contract domain types.

use microlp::{ComparisonOp, OptimizationDirection, Problem, SolutionStatus};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::time::Duration;
use tailcheck_ir::{DependencyId, Diagnostic, ResourceGroupId, WorkloadId};

/// Source class of a contract distribution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Provenance {
    Synthetic { source: String },
    Empirical { source: String },
    Measured { source: String },
    Configured { source: String },
    Inferred { source: String },
    Manual { source: String },
}

/// Contracted distribution entry: duration in milliseconds, probability, outcome.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutcomePoint(pub u64, pub f64, pub tailcheck_ir::Outcome);

/// Returns whether finite probabilities in `[0, 1]` can sum to one after
/// accounting for the adjacent-float enclosure used by the analyzer.
///
/// This does not normalize values or accept an arbitrary absolute epsilon.
pub fn has_normalized_probability_mass(probabilities: impl IntoIterator<Item = f64>) -> bool {
    let mut lower = 0.0;
    let mut upper = 0.0;
    let mut count = 0usize;
    let mut exact_ones = 0usize;
    let mut other_positive = false;
    for probability in probabilities {
        count += 1;
        if !probability.is_finite() || !(0.0..=1.0).contains(&probability) {
            return false;
        }
        if probability == 1.0 {
            exact_ones += 1;
        } else if probability > 0.0 {
            other_positive = true;
        }
        let (input_lower, input_upper) = if probability == 0.0 || probability == 1.0 {
            (probability, probability)
        } else {
            (
                next_down(probability).max(0.0),
                next_up(probability).min(1.0),
            )
        };
        lower = next_down(lower + input_lower).max(0.0);
        upper = next_up(upper + input_upper).min(1.0);
    }
    count > 0
        && exact_ones <= 1
        && !(exact_ones == 1 && other_positive)
        && lower <= 1.0
        && upper >= 1.0
}

fn next_up(value: f64) -> f64 {
    if value.is_nan() || value == f64::INFINITY {
        return value;
    }
    if value == 0.0 {
        return f64::from_bits(1);
    }
    let bits = value.to_bits();
    f64::from_bits(if value > 0.0 { bits + 1 } else { bits - 1 })
}

fn next_down(value: f64) -> f64 {
    if value.is_nan() || value == f64::NEG_INFINITY {
        return value;
    }
    if value == 0.0 {
        return -f64::from_bits(1);
    }
    let bits = value.to_bits();
    f64::from_bits(if value > 0.0 { bits - 1 } else { bits + 1 })
}

/// Inclusive load interval in requests per second.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoadRange {
    pub min_rps: f64,
    pub max_rps: f64,
}

/// Unit carried by a versioned load contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LoadUnit {
    RequestsPerSecond,
}

/// Versioned load and evidence assumptions for one dependency.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoadAssumptions {
    pub schema_version: u32,
    pub unit: LoadUnit,
    pub target_rps: f64,
    pub min_rps: f64,
    pub max_rps: f64,
    pub provenance: Provenance,
}

/// Versioned request shape used to qualify workload evidence.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkloadProfile {
    pub schema_version: u32,
    pub request_mix: BTreeMap<String, f64>,
    pub payload_bytes: Option<u64>,
    pub data_shape: Option<String>,
    pub provenance: Provenance,
}

/// Versioned deployment details that can affect measured latency.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeploymentContext {
    pub schema_version: u32,
    pub environment: String,
    pub region: Option<String>,
    pub runtime: String,
    pub instance_type: Option<String>,
    pub cpu_cores: Option<f64>,
    pub memory_mib: Option<u64>,
    pub config_fingerprint: Option<String>,
    pub provenance: Provenance,
}

/// Workload rates and deployment identity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Workload {
    pub id: WorkloadId,
    pub load_rps: f64,
    pub background_rps: f64,
    pub deployment: String,
    pub traffic_class: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub profile: Option<WorkloadProfile>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deployment_context: Option<DeploymentContext>,
}

/// Evidence metadata kept with every dependency distribution.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MeasurementMetadata {
    pub window: String,
    pub sample_count: u64,
    pub observed_load: LoadRange,
    pub expires_at: Option<String>,
}

/// One dependency's latency/outcome distribution under a declared load.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DependencyContract {
    pub id: DependencyId,
    pub workload: WorkloadId,
    pub load_rps: f64,
    pub load_range: LoadRange,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub load_assumptions: Option<LoadAssumptions>,
    pub resource_group: ResourceGroupId,
    /// Additional common-mode factors that affect this dependency.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub additional_resource_groups: Vec<ResourceGroupId>,
    /// Shared latent slowdown states declared for this resource group.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slowdown_states: Option<Vec<SlowdownState>>,
    /// Slowdown states for additional factors, keyed by resource-group id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub additional_slowdown_states: BTreeMap<ResourceGroupId, Vec<SlowdownState>>,
    /// Must be explicitly true before within-state calls are composed independently.
    #[serde(default)]
    pub conditional_independence: bool,
    /// Per-state conditional distribution, keyed by slowdown state id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub conditional_outcomes: BTreeMap<String, Vec<OutcomePoint>>,
    pub provenance: Provenance,
    pub measurement: MeasurementMetadata,
    pub outcomes: Vec<OutcomePoint>,
}

/// A shared latent state probability interval for one resource group.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlowdownState {
    pub id: String,
    pub probability_min: f64,
    pub probability_max: f64,
}

#[derive(Clone)]
struct SlowdownAssignment {
    key: String,
    states: BTreeMap<ResourceGroupId, String>,
}

fn slowdown_group_states(
    contract: &DependencyContract,
) -> BTreeMap<ResourceGroupId, Vec<SlowdownState>> {
    let mut groups = contract.additional_slowdown_states.clone();
    if let Some(states) = &contract.slowdown_states {
        groups.insert(contract.resource_group.clone(), states.clone());
    }
    groups
}

fn slowdown_assignments(
    groups: &BTreeMap<ResourceGroupId, Vec<SlowdownState>>,
) -> Option<Vec<SlowdownAssignment>> {
    if groups.is_empty() || groups.len() > 4 {
        return None;
    }
    let mut count = 1usize;
    for states in groups.values() {
        if states.is_empty() || states.len() > 64 {
            return None;
        }
        count = count.checked_mul(states.len())?;
        if count > 4096 {
            return None;
        }
    }
    let entries = groups.iter().collect::<Vec<_>>();
    let mut assignments = Vec::with_capacity(count);
    for mut index in 0..count {
        let mut selected = BTreeMap::new();
        for (group, states) in &entries {
            let state = &states[index % states.len()];
            index /= states.len();
            selected.insert((*group).clone(), state.id.clone());
        }
        let key = if selected.len() == 1 {
            selected.values().next()?.clone()
        } else {
            selected
                .iter()
                .map(|(group, state)| format!("{}={state}", group.as_str()))
                .collect::<Vec<_>>()
                .join("|")
        };
        assignments.push(SlowdownAssignment {
            key,
            states: selected,
        });
    }
    Some(assignments)
}

fn slowdown_marginal_compatibility_errors(contract: &DependencyContract) -> Vec<String> {
    let groups = slowdown_group_states(contract);
    let Some(assignments) = slowdown_assignments(&groups) else {
        return vec![
            "slowdown state Cartesian product exceeds its four-group/4096-state limit".into(),
        ];
    };
    if contract.outcomes.is_empty()
        || contract.outcomes.len() > 10_000
        || !has_normalized_probability_mass(
            contract
                .outcomes
                .iter()
                .map(|OutcomePoint(_, probability, _)| *probability),
        )
        || groups.values().flatten().any(|state| {
            state.id.trim().is_empty()
                || !state.probability_min.is_finite()
                || !state.probability_max.is_finite()
                || state.probability_min < 0.0
                || state.probability_min > state.probability_max
                || state.probability_max > 1.0
        })
        || contract.conditional_outcomes.len() != assignments.len()
        || contract.conditional_outcomes.values().any(|outcomes| {
            outcomes.is_empty()
                || outcomes.len() > 10_000
                || !has_normalized_probability_mass(
                    outcomes
                        .iter()
                        .map(|OutcomePoint(_, probability, _)| *probability),
                )
        })
    {
        return Vec::new();
    }
    let expected_keys = assignments
        .iter()
        .map(|assignment| assignment.key.as_str())
        .collect::<std::collections::BTreeSet<_>>();
    let actual_keys = contract
        .conditional_outcomes
        .keys()
        .map(String::as_str)
        .collect::<std::collections::BTreeSet<_>>();
    if expected_keys != actual_keys {
        return vec![
            "conditional distributions do not cover the joint slowdown-state assignments".into(),
        ];
    }
    let declared = aggregate_outcomes(&contract.outcomes);
    let mut keys = declared
        .keys()
        .copied()
        .collect::<std::collections::BTreeSet<_>>();
    let conditional = contract
        .conditional_outcomes
        .iter()
        .map(|(id, outcomes)| (id.as_str(), aggregate_outcomes(outcomes)))
        .collect::<BTreeMap<_, _>>();
    for outcomes in conditional.values() {
        keys.extend(outcomes.keys().copied());
    }
    if keys.len() > 2_048 {
        return vec!["slowdown mixture support exceeds 2048 distinct outcomes".into()];
    }
    let mut problem = Problem::new(OptimizationDirection::Minimize);
    problem.set_time_limit(Duration::from_millis(100));
    let joint_vars = assignments
        .iter()
        .map(|_| problem.add_var(0.0, (0.0, 1.0)))
        .collect::<Vec<_>>();
    problem.add_constraint(
        joint_vars.iter().map(|variable| (*variable, 1.0)),
        ComparisonOp::Eq,
        1.0,
    );
    for (group, states) in &groups {
        for state in states {
            let terms = assignments
                .iter()
                .zip(&joint_vars)
                .filter(|(assignment, _)| assignment.states.get(group) == Some(&state.id))
                .map(|(_, variable)| (*variable, 1.0))
                .collect::<Vec<_>>();
            problem.add_constraint(
                terms.iter().copied(),
                ComparisonOp::Ge,
                state.probability_min,
            );
            problem.add_constraint(terms, ComparisonOp::Le, state.probability_max);
        }
    }
    for key in &keys {
        let expected = declared.get(key).copied().unwrap_or(ProbabilityRange {
            lower: 0.0,
            upper: 0.0,
        });
        let terms = assignments
            .iter()
            .zip(&joint_vars)
            .map(|(assignment, variable)| {
                let probability = conditional
                    .get(assignment.key.as_str())
                    .and_then(|outcomes| outcomes.get(key))
                    .map(|range| (range.lower + range.upper) * 0.5)
                    .unwrap_or(0.0);
                (*variable, probability)
            })
            .collect::<Vec<_>>();
        problem.add_constraint(terms.iter().copied(), ComparisonOp::Ge, expected.lower);
        problem.add_constraint(terms, ComparisonOp::Le, expected.upper);
    }
    let solution = problem
        .solve()
        .ok()
        .and_then(|outcome| outcome.into_solution().ok());
    let Some(solution) = solution.filter(|solution| solution.status() == SolutionStatus::Optimal)
    else {
        return vec!["no joint slowdown-state probabilities preserve the declared marginal".into()];
    };
    let weights = joint_vars
        .iter()
        .map(|variable| solution.var_value_raw(*variable))
        .collect::<Vec<_>>();
    let sum = weights.iter().sum::<f64>();
    let tolerance = next_up((assignments.len() as f64 + 2.0) * 16.0 * f64::EPSILON);
    if !sum.is_finite()
        || (sum - 1.0).abs() > tolerance
        || weights
            .iter()
            .any(|weight| !weight.is_finite() || *weight < -tolerance || *weight > 1.0 + tolerance)
    {
        return vec!["joint slowdown feasibility solution failed independent verification".into()];
    }
    for (group, states) in &groups {
        for state in states {
            let probability = assignments
                .iter()
                .zip(&weights)
                .filter(|(assignment, _)| assignment.states.get(group) == Some(&state.id))
                .map(|(_, weight)| *weight)
                .sum::<f64>();
            if probability < state.probability_min - tolerance
                || probability > state.probability_max + tolerance
            {
                return vec![
                    "joint slowdown state marginal failed independent verification".into(),
                ];
            }
        }
    }
    for key in keys {
        let mixture = assignments
            .iter()
            .zip(&weights)
            .map(|(assignment, weight)| {
                conditional
                    .get(assignment.key.as_str())
                    .and_then(|outcomes| outcomes.get(&key))
                    .map(|range| (range.lower + range.upper) * 0.5)
                    .unwrap_or(0.0)
                    * weight
            })
            .sum::<f64>();
        let expected = declared.get(&key).copied().unwrap_or(ProbabilityRange {
            lower: 0.0,
            upper: 0.0,
        });
        if !mixture.is_finite()
            || mixture < expected.lower - tolerance
            || mixture > expected.upper + tolerance
        {
            return vec![format!(
                "conditional mixture for ({}, {:?}) failed independent verification",
                key.0, key.1
            )];
        }
    }
    Vec::new()
}

fn aggregate_outcomes(
    outcomes: &[OutcomePoint],
) -> BTreeMap<(u64, tailcheck_ir::Outcome), ProbabilityRange> {
    let mut aggregated = BTreeMap::<(u64, tailcheck_ir::Outcome), ProbabilityRange>::new();
    for OutcomePoint(ms, probability, outcome) in outcomes {
        let range = input_probability_bounds(*probability);
        let entry = aggregated
            .entry((*ms, *outcome))
            .or_insert(ProbabilityRange {
                lower: 0.0,
                upper: 0.0,
            });
        entry.lower = next_down(entry.lower + range.lower).max(0.0);
        entry.upper = next_up(entry.upper + range.upper).min(1.0);
    }
    aggregated
}

#[derive(Clone, Copy)]
struct ProbabilityRange {
    lower: f64,
    upper: f64,
}

fn input_probability_bounds(probability: f64) -> ProbabilityRange {
    if probability == 0.0 || probability == 1.0 {
        ProbabilityRange {
            lower: probability,
            upper: probability,
        }
    } else {
        ProbabilityRange {
            lower: next_down(probability).max(0.0),
            upper: next_up(probability).min(1.0),
        }
    }
}

/// Endpoint service-level objective and workload.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EndpointSlo {
    pub workload: WorkloadId,
    pub deadline_ms: u64,
    pub max_miss_probability: f64,
}

/// Project contract tables. BTreeMap ensures reproducible output ordering.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ContractSet {
    pub workloads: BTreeMap<WorkloadId, Workload>,
    pub resource_groups: BTreeMap<ResourceGroupId, String>,
    pub dependencies: BTreeMap<DependencyId, DependencyContract>,
    pub endpoints: BTreeMap<tailcheck_ir::EndpointId, EndpointSlo>,
}

/// Validates contract invariants and cross references without normalizing bad input.
pub fn validate_contracts(contracts: &ContractSet) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    let diag = |code: &str, path: String, message: String| Diagnostic {
        code: code.into(),
        path,
        message,
    };
    for (id, label) in &contracts.resource_groups {
        if label.trim().is_empty() {
            out.push(diag(
                "TCC021",
                format!("resource_groups.{id}"),
                "resource group name must not be empty".into(),
            ));
        }
    }
    for (id, w) in &contracts.workloads {
        if id != &w.id {
            out.push(diag(
                "TCC001",
                format!("workloads.{id}"),
                "map key and workload id differ".into(),
            ));
        }
        if !finite_nonnegative(w.load_rps) || w.load_rps <= 0.0 {
            out.push(diag(
                "TCC002",
                format!("workloads.{id}.load_rps"),
                "load_rps must be finite and greater than zero".into(),
            ));
        }
        if !finite_nonnegative(w.background_rps) {
            out.push(diag(
                "TCC003",
                format!("workloads.{id}.background_rps"),
                "background_rps must be finite and non-negative".into(),
            ));
        }
        if w.deployment.trim().is_empty() || w.traffic_class.trim().is_empty() {
            out.push(diag(
                "TCC004",
                format!("workloads.{id}"),
                "deployment and traffic_class are required".into(),
            ));
        }
        if let Some(profile) = &w.profile {
            let path = format!("workloads.{id}.profile");
            if profile.schema_version != 1 {
                out.push(diag(
                    "TCC024",
                    format!("{path}.schema_version"),
                    "unsupported workload profile schema version; expected 1".into(),
                ));
            }
            let has_characteristics = !profile.request_mix.is_empty()
                || profile.payload_bytes.is_some()
                || profile
                    .data_shape
                    .as_ref()
                    .is_some_and(|shape| !shape.trim().is_empty());
            if !has_characteristics {
                out.push(diag(
                    "TCC025",
                    path.clone(),
                    "profile must specify a request mix, payload size, or data shape".into(),
                ));
            }
            let mut mix_total = 0.0;
            let mut mix_weights_valid = true;
            if profile.request_mix.len() > 256 {
                out.push(diag(
                    "TCC037",
                    format!("{path}.request_mix"),
                    "request_mix supports at most 256 classes".into(),
                ));
            } else {
                for (class, weight) in &profile.request_mix {
                    if class.trim().is_empty()
                        || !weight.is_finite()
                        || !(0.0..=1.0).contains(weight)
                    {
                        mix_weights_valid = false;
                        out.push(diag(
                            "TCC026",
                            format!("{path}.request_mix.{class}"),
                            "request mix labels must be non-empty and weights finite in [0,1]"
                                .into(),
                        ));
                    } else {
                        mix_total += *weight;
                    }
                }
                if !profile.request_mix.is_empty()
                    && mix_weights_valid
                    && !has_normalized_probability_mass(profile.request_mix.values().copied())
                {
                    out.push(diag(
                        "TCC027",
                        format!("{path}.request_mix"),
                        format!("request mix weights sum to {mix_total}; expected 1 within adjacent-float rounding bounds"),
                    ));
                }
            }
            validate_provenance(
                &profile.provenance,
                &format!("{path}.provenance"),
                &mut out,
                &diag,
            );
            if profile
                .data_shape
                .as_ref()
                .is_some_and(|shape| shape.trim().is_empty())
            {
                out.push(diag(
                    "TCC028",
                    format!("{path}.data_shape"),
                    "data_shape must not be empty when supplied".into(),
                ));
            }
        }
        if let Some(deployment) = &w.deployment_context {
            let path = format!("workloads.{id}.deployment_context");
            if deployment.schema_version != 1 {
                out.push(diag(
                    "TCC029",
                    format!("{path}.schema_version"),
                    "unsupported deployment schema version; expected 1".into(),
                ));
            }
            if deployment.environment.trim().is_empty() || deployment.runtime.trim().is_empty() {
                out.push(diag(
                    "TCC030",
                    path.clone(),
                    "deployment environment and runtime are required".into(),
                ));
            }
            if deployment
                .region
                .as_ref()
                .is_some_and(|value| value.trim().is_empty())
                || deployment
                    .instance_type
                    .as_ref()
                    .is_some_and(|value| value.trim().is_empty())
            {
                out.push(diag(
                    "TCC031",
                    path.clone(),
                    "region and instance_type must not be empty when supplied".into(),
                ));
            }
            if deployment.cpu_cores.is_some() != deployment.memory_mib.is_some()
                || deployment
                    .cpu_cores
                    .is_some_and(|value| !value.is_finite() || value <= 0.0)
                || deployment.memory_mib == Some(0)
            {
                out.push(diag(
                    "TCC032",
                    path.clone(),
                    "CPU cores and memory_mib must be supplied together and be positive".into(),
                ));
            }
            if deployment.instance_type.is_none() && deployment.cpu_cores.is_none() {
                out.push(diag(
                    "TCC038",
                    path.clone(),
                    "deployment context requires an instance_type or CPU/memory resources".into(),
                ));
            }
            if deployment
                .config_fingerprint
                .as_ref()
                .is_some_and(|fingerprint| {
                    fingerprint.len() != 64
                        || !fingerprint.bytes().all(|byte| byte.is_ascii_hexdigit())
                })
            {
                out.push(diag(
                    "TCC033",
                    format!("{path}.config_fingerprint"),
                    "config_fingerprint must be a 64-character hexadecimal SHA-256 digest".into(),
                ));
            }
            validate_provenance(
                &deployment.provenance,
                &format!("{path}.provenance"),
                &mut out,
                &diag,
            );
        }
    }
    let mut slowdown_models = BTreeMap::<ResourceGroupId, Vec<SlowdownState>>::new();
    let mut slowdown_validation_models = 0usize;
    let mut slowdown_validation_rows = 0usize;
    for (id, d) in &contracts.dependencies {
        let p = format!("dependencies.{id}");
        if id != &d.id {
            out.push(diag(
                "TCC005",
                p.clone(),
                "map key and dependency id differ".into(),
            ));
        }
        if !contracts.workloads.contains_key(&d.workload) {
            out.push(diag(
                "TCC006",
                format!("{p}.workload"),
                format!("unknown workload {}", d.workload),
            ));
        }
        if !contracts.resource_groups.contains_key(&d.resource_group) {
            out.push(diag(
                "TCC007",
                format!("{p}.resource_group"),
                format!("unknown resource group {}", d.resource_group),
            ));
        }
        let mut dependency_groups = vec![d.resource_group.clone()];
        dependency_groups.extend(d.additional_resource_groups.iter().cloned());
        let unique_groups = dependency_groups
            .iter()
            .collect::<std::collections::BTreeSet<_>>();
        if unique_groups.len() != dependency_groups.len() {
            out.push(diag(
                "TCC050",
                format!("{p}.additional_resource_groups"),
                "a resource group may appear only once per dependency".into(),
            ));
        }
        for group in &d.additional_resource_groups {
            if !contracts.resource_groups.contains_key(group) {
                out.push(diag(
                    "TCC007",
                    format!("{p}.additional_resource_groups"),
                    format!("unknown resource group {group}"),
                ));
            }
        }
        let group_states = slowdown_group_states(d);
        if !group_states.is_empty() {
            if !d.conditional_independence {
                out.push(diag(
                    "TCC049",
                    format!("{p}.conditional_independence"),
                    "resource-group evaluation requires an explicit conditional_independence = true assertion".into(),
                ));
            }
            if group_states.len() != dependency_groups.len() {
                out.push(diag(
                    "TCC050",
                    format!("{p}.slowdown_states"),
                    "every resource group used by a slowdown-modeled dependency must provide states".into(),
                ));
            }
            for (group, states) in &group_states {
                let state_ids = states
                    .iter()
                    .map(|state| state.id.as_str())
                    .collect::<std::collections::BTreeSet<_>>();
                let model_valid = !states.is_empty()
                    && states.len() <= 64
                    && state_ids.len() == states.len()
                    && states.iter().all(|state| {
                        !state.id.trim().is_empty()
                            && state.id.len() <= 64
                            && state.id.bytes().all(|byte| {
                                byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-')
                            })
                            && state.probability_min.is_finite()
                            && state.probability_max.is_finite()
                            && 0.0 <= state.probability_min
                            && state.probability_min <= state.probability_max
                            && state.probability_max <= 1.0
                    })
                    && states
                        .iter()
                        .map(|state| state.probability_min)
                        .sum::<f64>()
                        <= 1.0
                    && states
                        .iter()
                        .map(|state| state.probability_max)
                        .sum::<f64>()
                        >= 1.0;
                if !model_valid {
                    out.push(diag(
                        "TCC041",
                        format!("{p}.slowdown_states.{group}"),
                        "slowdown states require unique ids and valid probability ranges that can sum to one; at most 64 states are allowed".into(),
                    ));
                }
                if let Some(existing) = slowdown_models.get(group) {
                    if existing != states {
                        out.push(diag(
                            "TCC042",
                            format!("{p}.slowdown_states.{group}"),
                            "dependencies using a resource group must declare identical slowdown states".into(),
                        ));
                    }
                } else {
                    slowdown_models.insert(group.clone(), states.clone());
                }
            }
            let expected_assignments = slowdown_assignments(&group_states);
            let expected_ids = expected_assignments
                .as_ref()
                .map(|assignments| {
                    assignments
                        .iter()
                        .map(|assignment| assignment.key.as_str())
                        .collect::<std::collections::BTreeSet<_>>()
                })
                .unwrap_or_default();
            let actual_ids = d
                .conditional_outcomes
                .keys()
                .map(String::as_str)
                .collect::<std::collections::BTreeSet<_>>();
            if expected_assignments.is_none() {
                out.push(diag(
                    "TCC050",
                    format!("{p}.slowdown_states"),
                    "joint slowdown-state expansion exceeds four groups or 4096 combinations"
                        .into(),
                ));
            } else if expected_ids != actual_ids {
                out.push(diag(
                    "TCC043",
                    format!("{p}.conditional_outcomes"),
                    "conditional outcomes must provide exactly one distribution for each slowdown state".into(),
                ));
            }
            for (state_id, outcomes) in &d.conditional_outcomes {
                if outcomes.is_empty()
                    || outcomes.len() > 10_000
                    || !has_normalized_probability_mass(
                        outcomes
                            .iter()
                            .map(|OutcomePoint(_, probability, _)| *probability),
                    )
                {
                    out.push(diag(
                        "TCC044",
                        format!("{p}.conditional_outcomes.{state_id}"),
                        "conditional distribution must be non-empty, bounded in size, and normalized".into(),
                    ));
                }
            }
            let model_rows = d
                .conditional_outcomes
                .values()
                .try_fold(d.outcomes.len(), |total, outcomes| {
                    total.checked_add(outcomes.len())
                });
            if slowdown_validation_models >= 128
                || model_rows.is_none_or(|rows| {
                    rows > 100_000
                        || slowdown_validation_rows
                            .checked_add(rows)
                            .is_none_or(|total| total > 100_000)
                })
            {
                out.push(diag(
                    "TCC048",
                    format!("{p}.conditional_outcomes"),
                    "aggregate slowdown-model validation limit exceeded (128 dependencies or 100000 outcome rows)".into(),
                ));
            } else {
                slowdown_validation_models += 1;
                slowdown_validation_rows += model_rows.unwrap_or_default();
                for message in slowdown_marginal_compatibility_errors(d) {
                    out.push(diag("TCC047", format!("{p}.conditional_outcomes"), message));
                }
            }
        } else if !d.conditional_outcomes.is_empty() || d.conditional_independence {
            out.push(diag(
                "TCC045",
                format!("{p}.conditional_outcomes"),
                "conditional outcomes require a resource-group slowdown model".into(),
            ));
        }
        if !finite_nonnegative(d.load_rps) || d.load_rps <= 0.0 {
            out.push(diag(
                "TCC008",
                format!("{p}.load_rps"),
                "load_rps must be finite and greater than zero".into(),
            ));
        }
        if !valid_range(&d.load_range) {
            out.push(diag(
                "TCC009",
                format!("{p}.load_range"),
                "load range must be finite, non-negative, and max >= min".into(),
            ));
        }
        if let Some(load) = &d.load_assumptions {
            if load.schema_version != 1 {
                out.push(diag(
                    "TCC034",
                    format!("{p}.load_assumptions.schema_version"),
                    "unsupported load contract schema version; expected 1".into(),
                ));
            }
            let load_range = LoadRange {
                min_rps: load.min_rps,
                max_rps: load.max_rps,
            };
            if !finite_nonnegative(load.target_rps)
                || load.target_rps <= 0.0
                || !valid_range(&load_range)
            {
                out.push(diag(
                    "TCC035",
                    format!("{p}.load_assumptions"),
                    "target and load range must be finite, positive/non-negative as appropriate, and ordered".into(),
                ));
            }
            if load.target_rps != d.load_rps
                || load.min_rps != d.load_range.min_rps
                || load.max_rps != d.load_range.max_rps
            {
                out.push(diag(
                    "TCC036",
                    format!("{p}.load_assumptions"),
                    "load assumptions must match the dependency target and evidence range".into(),
                ));
            }
            validate_provenance(
                &load.provenance,
                &format!("{p}.load_assumptions.provenance"),
                &mut out,
                &diag,
            );
        }
        if !valid_range(&d.measurement.observed_load) {
            out.push(diag(
                "TCC010",
                format!("{p}.measurement.observed_load"),
                "observed load range is invalid".into(),
            ));
        }
        if d.measurement.window.trim().is_empty() {
            out.push(diag(
                "TCC011",
                format!("{p}.measurement.window"),
                "measurement window is required".into(),
            ));
        }
        if matches!(
            &d.provenance,
            Provenance::Empirical { .. } | Provenance::Measured { .. }
        ) && d.measurement.sample_count == 0
        {
            out.push(diag(
                "TCC012",
                format!("{p}.measurement.sample_count"),
                "empirical contracts require a positive sample count".into(),
            ));
        }
        validate_provenance(&d.provenance, &format!("{p}.provenance"), &mut out, &diag);
        if !d.outcomes.is_empty() {
            let mut sum = 0.0;
            let mut probabilities_valid = true;
            for (i, OutcomePoint(_ms, probability, _outcome)) in d.outcomes.iter().enumerate() {
                if !probability.is_finite() || !(0.0..=1.0).contains(probability) {
                    probabilities_valid = false;
                    out.push(diag(
                        "TCC014",
                        format!("dependencies.{id}.outcomes[{i}].probability"),
                        "probability must be finite and in [0,1]".into(),
                    ));
                } else {
                    sum += *probability;
                }
            }
            if probabilities_valid
                && !has_normalized_probability_mass(
                    d.outcomes
                        .iter()
                        .map(|OutcomePoint(_, probability, _)| *probability),
                )
            {
                out.push(diag(
                    "TCC015",
                    format!("{p}.outcomes"),
                    format!("probabilities sum to {sum}; expected 1 within adjacent-float rounding bounds"),
                ));
            }
        } else {
            out.push(diag(
                "TCC016",
                format!("{p}.outcomes"),
                "at least one outcome is required".into(),
            ));
        }
        if d.load_rps < d.load_range.min_rps || d.load_rps > d.load_range.max_rps {
            out.push(diag(
                "TCC017",
                format!("{p}.load_rps"),
                "contract load is outside its validated load range".into(),
            ));
        }
        if d.measurement.observed_load.min_rps < d.load_range.min_rps
            || d.measurement.observed_load.max_rps > d.load_range.max_rps
        {
            out.push(diag(
                "TCC022",
                format!("{p}.measurement.observed_load"),
                "observed load range must be inside the contract load range".into(),
            ));
        }
        if d.load_rps < d.measurement.observed_load.min_rps
            || d.load_rps > d.measurement.observed_load.max_rps
        {
            out.push(diag(
                "TCC023",
                format!("{p}.load_rps"),
                "contract load must lie inside the observed load range".into(),
            ));
        }
    }
    for (group, states) in slowdown_models {
        for dependency in contracts.dependencies.values().filter(|dependency| {
            dependency.resource_group == group
                || dependency.additional_resource_groups.contains(&group)
        }) {
            if slowdown_group_states(dependency).get(&group) != Some(&states) {
                out.push(diag(
                    "TCC046",
                    format!("dependencies.{}.slowdown_states", dependency.id),
                    "every dependency assigned to a modeled resource group must declare the shared slowdown states and its conditional distribution".into(),
                ));
            }
        }
    }
    for (id, s) in &contracts.endpoints {
        let p = format!("endpoints.{id}");
        if !contracts.workloads.contains_key(&s.workload) {
            out.push(diag(
                "TCC018",
                format!("{p}.workload"),
                format!("unknown workload {}", s.workload),
            ));
        }
        if s.deadline_ms == 0 {
            out.push(diag(
                "TCC019",
                format!("{p}.deadline_ms"),
                "deadline must be greater than zero".into(),
            ));
        }
        if !s.max_miss_probability.is_finite() || !(0.0..=1.0).contains(&s.max_miss_probability) {
            out.push(diag(
                "TCC020",
                format!("{p}.max_miss_probability"),
                "SLO budget must be finite and in [0,1]".into(),
            ));
        }
    }
    out
}
fn validate_provenance(
    provenance: &Provenance,
    path: &str,
    out: &mut Vec<Diagnostic>,
    diag: &impl Fn(&str, String, String) -> Diagnostic,
) {
    let source = match provenance {
        Provenance::Synthetic { source }
        | Provenance::Empirical { source }
        | Provenance::Measured { source }
        | Provenance::Configured { source }
        | Provenance::Inferred { source }
        | Provenance::Manual { source } => source,
    };
    if source.trim().is_empty() || source.len() > 1024 {
        out.push(diag(
            "TCC013",
            format!("{path}.source"),
            "provenance source must contain 1 to 1024 bytes".into(),
        ));
    }
}

fn finite_nonnegative(v: f64) -> bool {
    v.is_finite() && v >= 0.0
}
fn valid_range(r: &LoadRange) -> bool {
    finite_nonnegative(r.min_rps) && finite_nonnegative(r.max_rps) && r.max_rps >= r.min_rps
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn normalized_mass_uses_adjacent_float_bounds_without_epsilon_slack() {
        assert!(has_normalized_probability_mass([0.1, 0.2, 0.7]));
        assert!(has_normalized_probability_mass([0.0, 0.4, 0.6]));
        assert!(!has_normalized_probability_mass([0.4]));
        assert!(!has_normalized_probability_mass([0.4, 0.599_999_999_5]));
        assert!(!has_normalized_probability_mass([f64::NAN, 1.0]));
        assert!(!has_normalized_probability_mass([1.0, f64::from_bits(1)]));
    }

    #[test]
    fn outcome_probability_rows_round_trip_without_mass_repair() {
        let outcomes = vec![
            OutcomePoint(1, 0.0, tailcheck_ir::Outcome::Success),
            OutcomePoint(2, 0.25, tailcheck_ir::Outcome::RetryableError),
            OutcomePoint(3, 0.75, tailcheck_ir::Outcome::TerminalError),
        ];
        let encoded = serde_json::to_string(&outcomes).unwrap();
        let decoded: Vec<OutcomePoint> = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, outcomes);
        let probabilities: Vec<_> = decoded.iter().map(|row| row.1).collect();
        assert!(has_normalized_probability_mass(probabilities));
    }

    #[test]
    fn versioned_context_and_provenance_round_trip() {
        let load = LoadAssumptions {
            schema_version: 1,
            unit: LoadUnit::RequestsPerSecond,
            target_rps: 10.0,
            min_rps: 1.0,
            max_rps: 20.0,
            provenance: Provenance::Measured {
                source: "load test report".into(),
            },
        };
        let profile = WorkloadProfile {
            schema_version: 1,
            request_mix: BTreeMap::from([("standard".into(), 0.75), ("priority".into(), 0.25)]),
            payload_bytes: Some(512),
            data_shape: Some("checkout-v1".into()),
            provenance: Provenance::Inferred {
                source: "sampled request classes".into(),
            },
        };
        let deployment = DeploymentContext {
            schema_version: 1,
            environment: "staging".into(),
            region: Some("us-east-1".into()),
            runtime: "rust-1.85".into(),
            instance_type: Some("c7g.large".into()),
            cpu_cores: Some(2.0),
            memory_mib: Some(4096),
            config_fingerprint: Some("a".repeat(64)),
            provenance: Provenance::Manual {
                source: "deployment manifest".into(),
            },
        };
        let encoded = serde_json::to_string(&(&load, &profile, &deployment)).unwrap();
        let decoded: (LoadAssumptions, WorkloadProfile, DeploymentContext) =
            serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, (load, profile, deployment));
    }

    #[test]
    fn rejects_non_normalized_distribution_without_repair() {
        let w = WorkloadId::new("w").unwrap();
        let d = DependencyId::new("d").unwrap();
        let g = ResourceGroupId::new("g").unwrap();
        let c = ContractSet {
            workloads: BTreeMap::from([(
                w.clone(),
                Workload {
                    id: w.clone(),
                    load_rps: 10.0,
                    background_rps: 0.0,
                    deployment: "demo".into(),
                    traffic_class: "x".into(),
                    profile: None,
                    deployment_context: None,
                },
            )]),
            resource_groups: BTreeMap::from([(g.clone(), "db".into())]),
            dependencies: BTreeMap::from([(
                d.clone(),
                DependencyContract {
                    id: d,
                    workload: w,
                    load_rps: 10.0,
                    load_range: LoadRange {
                        min_rps: 1.0,
                        max_rps: 20.0,
                    },
                    load_assumptions: None,
                    resource_group: g,
                    additional_resource_groups: Vec::new(),
                    additional_slowdown_states: BTreeMap::new(),
                    slowdown_states: None,
                    conditional_independence: false,
                    conditional_outcomes: BTreeMap::new(),
                    provenance: Provenance::Synthetic {
                        source: "test".into(),
                    },
                    measurement: MeasurementMetadata {
                        window: "fixture".into(),
                        sample_count: 0,
                        observed_load: LoadRange {
                            min_rps: 1.0,
                            max_rps: 20.0,
                        },
                        expires_at: None,
                    },
                    outcomes: vec![OutcomePoint(2, 0.4, tailcheck_ir::Outcome::Success)],
                },
            )]),
            endpoints: BTreeMap::new(),
        };
        assert!(validate_contracts(&c).iter().any(|d| d.code == "TCC015"));
    }
}
