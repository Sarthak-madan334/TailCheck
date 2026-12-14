//! Outcome-aware finite PMF composition. Composition requires an explicit independence assertion.
use microlp::{ComparisonOp, OptimizationDirection, Problem, SolutionStatus};
use serde::{Deserialize, Serialize};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;
use tailcheck_contracts::{ContractSet, EndpointSlo, has_normalized_probability_mass};
use tailcheck_ir::{
    CancelPolicy, CountSpec, EndpointId, ExecutionGraph, NodeId, Operation, Outcome, RepeatMode,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Completion {
    Sequential,
    ParallelAll,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dependence {
    Independent,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mass {
    pub duration_ms: u64,
    pub outcome: Outcome,
    pub probability: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Pmf {
    pub masses: Vec<Mass>,
    probability_bounds: Vec<ProbabilityBounds>,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProbabilityBounds {
    pub lower: f64,
    pub upper: f64,
}
/// Event-level bounds that do not require a joint call distribution.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct EndpointBounds {
    pub deadline_miss: ProbabilityBounds,
    pub latency_miss: ProbabilityBounds,
    pub unsuccessful: ProbabilityBounds,
}
#[derive(Clone, Debug, PartialEq)]
pub enum AnalysisError {
    Empty,
    InvalidProbability,
    InvalidMass(f64),
    SupportLimit { needed: usize, limit: usize },
    WorkLimit,
    MissingIndependenceAssertion,
    Unsupported(String),
    MissingReference(String),
}
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_support: usize,
    pub max_intermediate: usize,
    pub max_operations: usize,
    pub max_work: usize,
    pub max_joint_states: usize,
}
impl Default for Limits {
    fn default() -> Self {
        Self {
            max_support: 100_000,
            max_intermediate: 100_000,
            max_operations: 100_000,
            max_work: 1_000_000,
            max_joint_states: 16_384,
        }
    }
}
thread_local! {
    static ENDPOINT_WORK: Cell<Option<(usize, usize)>> = const { Cell::new(None) };
}
struct WorkScope(Option<(usize, usize)>);
impl Drop for WorkScope {
    fn drop(&mut self) {
        ENDPOINT_WORK.with(|counter| counter.set(self.0));
    }
}
fn charge_work(units: usize) -> Result<(), AnalysisError> {
    ENDPOINT_WORK.with(|counter| {
        if let Some((spent, limit)) = counter.get() {
            let next = spent.checked_add(units).ok_or(AnalysisError::WorkLimit)?;
            if next > limit {
                return Err(AnalysisError::WorkLimit);
            }
            counter.set(Some((next, limit)));
        }
        Ok(())
    })
}
// TOML decimals arrive as f64. Each interior value encloses its source rounding
// in the adjacent floats; zero and one remain exact probabilities.
fn input_bounds(value: f64) -> ProbabilityBounds {
    if value == 0.0 || value == 1.0 {
        ProbabilityBounds {
            lower: value,
            upper: value,
        }
    } else {
        ProbabilityBounds {
            lower: next_down(value),
            upper: next_up(value),
        }
    }
}
fn add_bounds(a: ProbabilityBounds, b: ProbabilityBounds) -> ProbabilityBounds {
    ProbabilityBounds {
        lower: next_down(a.lower + b.lower).max(0.0),
        upper: next_up(a.upper + b.upper).min(1.0),
    }
}
fn mul_bounds(a: ProbabilityBounds, b: ProbabilityBounds) -> ProbabilityBounds {
    ProbabilityBounds {
        lower: next_down(a.lower * b.lower).max(0.0),
        upper: next_up(a.upper * b.upper).min(1.0),
    }
}
fn add_mass_bounds<K: Ord>(
    map: &mut BTreeMap<K, ProbabilityBounds>,
    key: K,
    value: ProbabilityBounds,
) {
    let entry = map.entry(key).or_insert(ProbabilityBounds {
        lower: 0.0,
        upper: 0.0,
    });
    *entry = add_bounds(*entry, value);
}
impl Pmf {
    /// Validates a discrete PMF without normalizing it.
    pub fn new(masses: Vec<Mass>) -> Result<Self, AnalysisError> {
        if masses.is_empty() {
            return Err(AnalysisError::Empty);
        }
        for mass in &masses {
            if !mass.probability.is_finite() || !(0.0..=1.0).contains(&mass.probability) {
                return Err(AnalysisError::InvalidProbability);
            }
        }
        if !has_normalized_probability_mass(masses.iter().map(|mass| mass.probability)) {
            return Err(AnalysisError::InvalidMass(
                masses.iter().map(|mass| mass.probability).sum(),
            ));
        }
        let mut merged = BTreeMap::<(u64, Outcome), ProbabilityBounds>::new();
        for mass in masses {
            if mass.probability == 0.0 {
                continue;
            }
            let key = (mass.duration_ms, mass.outcome);
            let entry = merged.entry(key).or_insert(ProbabilityBounds {
                lower: 0.0,
                upper: 0.0,
            });
            *entry = add_bounds(*entry, input_bounds(mass.probability));
        }
        Self::from_bounds(merged)
    }

    fn from_bounds(
        merged: BTreeMap<(u64, Outcome), ProbabilityBounds>,
    ) -> Result<Self, AnalysisError> {
        if merged.is_empty() {
            return Err(AnalysisError::Empty);
        }
        let mut total = ProbabilityBounds {
            lower: 0.0,
            upper: 0.0,
        };
        for bounds in merged.values() {
            if !bounds.lower.is_finite()
                || !bounds.upper.is_finite()
                || bounds.lower < 0.0
                || bounds.upper > 1.0
                || bounds.lower > bounds.upper
            {
                return Err(AnalysisError::InvalidProbability);
            }
            total = add_bounds(total, *bounds);
        }
        if total.lower > 1.0 || total.upper < 1.0 {
            return Err(AnalysisError::InvalidMass(total.upper));
        }
        let mut masses = Vec::with_capacity(merged.len());
        let mut probability_bounds = Vec::with_capacity(merged.len());
        for ((duration_ms, outcome), bounds) in merged {
            if bounds.upper == 0.0 {
                continue;
            }
            let probability = (bounds.lower + bounds.upper) * 0.5;
            masses.push(Mass {
                duration_ms,
                outcome,
                probability,
            });
            probability_bounds.push(bounds);
        }
        if masses.is_empty() {
            return Err(AnalysisError::Empty);
        }
        Ok(Self {
            masses,
            probability_bounds,
        })
    }

    pub fn compose(
        &self,
        other: &Self,
        mode: Completion,
        dependence: Option<Dependence>,
        limits: Limits,
    ) -> Result<Self, AnalysisError> {
        if dependence != Some(Dependence::Independent) {
            return Err(AnalysisError::MissingIndependenceAssertion);
        }
        let expanded = if mode == Completion::Sequential {
            self.masses
                .iter()
                .filter(|m| m.outcome == Outcome::Success)
                .count()
        } else {
            self.masses.len()
        };
        let stopped = self.masses.len() - expanded;
        let needed = expanded
            .checked_mul(other.masses.len())
            .and_then(|n| n.checked_add(stopped))
            .ok_or(AnalysisError::SupportLimit {
                needed: usize::MAX,
                limit: limits.max_support,
            })?;
        if needed > limits.max_work {
            return Err(AnalysisError::WorkLimit);
        }
        if needed > limits.max_support {
            return Err(AnalysisError::SupportLimit {
                needed,
                limit: limits.max_support,
            });
        }
        if needed > limits.max_intermediate {
            return Err(AnalysisError::SupportLimit {
                needed,
                limit: limits.max_intermediate,
            });
        }
        charge_work(needed)?;
        let mut merged = BTreeMap::<(u64, Outcome), ProbabilityBounds>::new();
        for (i, a) in self.masses.iter().enumerate() {
            if mode == Completion::Sequential && a.outcome != Outcome::Success {
                add_mass_bounds(
                    &mut merged,
                    (a.duration_ms, a.outcome),
                    self.probability_bounds[i],
                );
                continue;
            }
            for (j, b) in other.masses.iter().enumerate() {
                let probability =
                    mul_bounds(self.probability_bounds[i], other.probability_bounds[j]);
                let duration_ms = match mode {
                    Completion::Sequential => a
                        .duration_ms
                        .checked_add(b.duration_ms)
                        .ok_or(AnalysisError::WorkLimit)?,
                    Completion::ParallelAll => a.duration_ms.max(b.duration_ms),
                };
                let outcome = combine_outcome(a.outcome, b.outcome);
                add_mass_bounds(&mut merged, (duration_ms, outcome), probability);
            }
        }
        Self::from_bounds(merged)
    }

    pub fn deadline_miss(&self, deadline_ms: u64) -> ProbabilityBounds {
        self.probability_for(|m| m.duration_ms > deadline_ms || m.outcome != Outcome::Success)
    }
    pub fn latency_miss(&self, deadline_ms: u64) -> ProbabilityBounds {
        self.probability_for(|m| m.duration_ms > deadline_ms)
    }
    pub fn unsuccessful(&self) -> ProbabilityBounds {
        self.probability_for(|m| m.outcome != Outcome::Success)
    }
    fn probability_for(&self, event: impl Fn(&Mass) -> bool) -> ProbabilityBounds {
        let mut total = ProbabilityBounds {
            lower: 0.0,
            upper: 0.0,
        };
        for (i, mass) in self.masses.iter().enumerate() {
            if event(mass) {
                total = add_bounds(total, self.probability_bounds[i]);
            }
        }
        total
    }
}
/// Evaluate an endpoint using only the explicitly asserted independent composition model.
/// The returned distribution is conditional on the supplied dependency contracts.
pub fn evaluate_endpoint(
    endpoint_id: &EndpointId,
    _endpoint: &EndpointSlo,
    graph: &ExecutionGraph,
    contracts: &ContractSet,
    dependence: Option<Dependence>,
    limits: Limits,
) -> Result<(Pmf, ProbabilityBounds), AnalysisError> {
    if dependence != Some(Dependence::Independent) {
        return Err(AnalysisError::MissingIndependenceAssertion);
    }
    let _scope =
        ENDPOINT_WORK.with(|counter| WorkScope(counter.replace(Some((0, limits.max_work)))));
    let root = graph
        .roots
        .get(endpoint_id)
        .ok_or_else(|| AnalysisError::MissingReference(format!("endpoint {endpoint_id}")))?;
    let mut branch_conditions = BTreeSet::new();
    let mut visited = BTreeSet::new();
    let mut pending = vec![root.clone()];
    let mut operations = 0usize;
    while let Some(id) = pending.pop() {
        if !visited.insert(id.clone()) {
            continue;
        }
        operations = operations.checked_add(1).ok_or(AnalysisError::WorkLimit)?;
        if operations > limits.max_operations {
            return Err(AnalysisError::WorkLimit);
        }
        let node = graph
            .nodes
            .get(&id)
            .ok_or_else(|| AnalysisError::MissingReference(id.to_string()))?;
        if let Operation::Branch { condition, .. } = &node.operation {
            branch_conditions.insert(condition.as_str());
        }
        pending.extend(node.operation.child_ids().into_iter().cloned());
    }
    if branch_conditions.len() > 1 {
        return Err(AnalysisError::Unsupported(
            "multiple branch conditions require a joint condition model".into(),
        ));
    }
    let pmf = if let Some(condition) = branch_conditions.first().copied() {
        let probability_yes = *graph
            .conditions
            .get(condition)
            .ok_or_else(|| AnalysisError::MissingReference(format!("condition {condition}")))?;
        let mut arms = Vec::with_capacity(2);
        for (probability, decision) in [(1.0 - probability_yes, false), (probability_yes, true)] {
            if probability == 0.0 {
                continue;
            }
            arms.push((
                probability,
                evaluate_node(
                    root,
                    graph,
                    contracts,
                    limits,
                    0,
                    &mut operations,
                    Some((condition, decision)),
                )?,
            ));
        }
        mix_pmfs(arms, limits)?
    } else {
        evaluate_node(root, graph, contracts, limits, 0, &mut operations, None)?
    };
    let bounds = pmf.deadline_miss(_endpoint.deadline_ms);
    Ok((pmf, bounds))
}

/// Bounds a root call, sequence, or parallel-all of direct calls without
/// assuming dependence. More complex graphs are rejected rather than composed
/// as if their child distributions were independent.
pub fn evaluate_unrestricted_direct_calls(
    endpoint_id: &EndpointId,
    endpoint: &EndpointSlo,
    graph: &ExecutionGraph,
    contracts: &ContractSet,
    limits: Limits,
) -> Result<EndpointBounds, AnalysisError> {
    let _scope =
        ENDPOINT_WORK.with(|counter| WorkScope(counter.replace(Some((0, limits.max_work)))));
    let root = graph
        .roots
        .get(endpoint_id)
        .ok_or_else(|| AnalysisError::MissingReference(format!("endpoint {endpoint_id}")))?;
    if limits.max_operations == 0 {
        return Err(AnalysisError::WorkLimit);
    }
    charge_work(1)?;
    let root_node = graph
        .nodes
        .get(root)
        .ok_or_else(|| AnalysisError::MissingReference(root.to_string()))?;
    let (calls, parallel) = match &root_node.operation {
        Operation::Call { contract } => (vec![contract], true),
        Operation::ParallelAll { children } => {
            if children.is_empty() {
                return Err(AnalysisError::Empty);
            }
            if children
                .len()
                .checked_add(1)
                .is_none_or(|count| count > limits.max_operations)
            {
                return Err(AnalysisError::WorkLimit);
            }
            let mut calls = Vec::with_capacity(children.len());
            for child in children {
                let node = graph
                    .nodes
                    .get(child)
                    .ok_or_else(|| AnalysisError::MissingReference(child.to_string()))?;
                match &node.operation {
                    Operation::Call { contract } => calls.push(contract),
                    _ => {
                        return Err(AnalysisError::Unsupported(
                            "unrestricted bounds currently support only direct calls under a root parallel_all".into(),
                        ));
                    }
                }
            }
            (calls, true)
        }
        Operation::Sequential { children } => {
            if children.is_empty() {
                return Err(AnalysisError::Empty);
            }
            if children
                .len()
                .checked_add(1)
                .is_none_or(|count| count > limits.max_operations)
            {
                return Err(AnalysisError::WorkLimit);
            }
            let mut calls = Vec::with_capacity(children.len());
            for child in children {
                let node = graph
                    .nodes
                    .get(child)
                    .ok_or_else(|| AnalysisError::MissingReference(child.to_string()))?;
                match &node.operation {
                    Operation::Call { contract } => calls.push(contract),
                    _ => {
                        return Err(AnalysisError::Unsupported(
                            "unrestricted bounds currently support only direct calls under a root sequence or parallel_all".into(),
                        ));
                    }
                }
            }
            (calls, false)
        }
        _ => {
            return Err(AnalysisError::Unsupported(
                "unrestricted bounds currently support a call or root sequence/parallel_all of direct calls".into(),
            ));
        }
    };

    let call_count = calls.len();
    let mut pmfs = Vec::with_capacity(call_count);
    let mut definite_deadline_events = Vec::with_capacity(call_count);
    let mut possible_deadline_events = Vec::with_capacity(call_count);
    let mut definite_latency_events = Vec::with_capacity(call_count);
    let mut possible_latency_events = Vec::with_capacity(call_count);
    let mut failure_events = Vec::with_capacity(call_count);
    let sequential_threshold = if parallel {
        endpoint.deadline_ms
    } else {
        endpoint.deadline_ms / u64::try_from(call_count).map_err(|_| AnalysisError::WorkLimit)?
    };
    for contract_id in calls {
        let contract = contracts
            .dependencies
            .get(contract_id)
            .ok_or_else(|| AnalysisError::MissingReference(contract_id.to_string()))?;
        if contract.outcomes.len() > limits.max_support
            || contract.outcomes.len() > limits.max_intermediate
        {
            return Err(AnalysisError::SupportLimit {
                needed: contract.outcomes.len(),
                limit: limits.max_support.min(limits.max_intermediate),
            });
        }
        charge_work(contract.outcomes.len())?;
        let pmf = Pmf::new(
            contract
                .outcomes
                .iter()
                .map(|outcome| Mass {
                    duration_ms: outcome.0,
                    probability: outcome.1,
                    outcome: outcome.2,
                })
                .collect(),
        )?;
        let deadline_miss = pmf.deadline_miss(endpoint.deadline_ms);
        let possible_deadline = if parallel {
            deadline_miss
        } else {
            pmf.probability_for(|mass| {
                mass.duration_ms > sequential_threshold || mass.outcome != Outcome::Success
            })
        };
        let latency_miss = pmf.latency_miss(endpoint.deadline_ms);
        let possible_latency = if parallel {
            latency_miss
        } else {
            pmf.probability_for(|mass| mass.duration_ms > sequential_threshold)
        };
        definite_deadline_events.push(deadline_miss);
        possible_deadline_events.push(possible_deadline);
        definite_latency_events.push(if parallel || pmfs.is_empty() {
            latency_miss
        } else {
            ProbabilityBounds {
                lower: 0.0,
                upper: 0.0,
            }
        });
        possible_latency_events.push(possible_latency);
        failure_events.push(pmf.unsuccessful());
        pmfs.push(pmf);
    }
    let mut joint_state_count = 1usize;
    for pmf in &pmfs {
        joint_state_count = joint_state_count.saturating_mul(pmf.masses.len());
        if joint_state_count > limits.max_joint_states {
            break;
        }
    }
    if joint_state_count > limits.max_joint_states {
        return Ok(EndpointBounds {
            deadline_miss: ProbabilityBounds {
                lower: frechet_union_bounds(&definite_deadline_events)?.lower,
                upper: frechet_union_bounds(&possible_deadline_events)?.upper,
            },
            latency_miss: ProbabilityBounds {
                lower: frechet_union_bounds(&definite_latency_events)?.lower,
                upper: frechet_union_bounds(&possible_latency_events)?.upper,
            },
            unsuccessful: frechet_union_bounds(&failure_events)?,
        });
    }
    let deadline_miss = joint_event_bounds(
        &pmfs,
        |state| {
            if parallel {
                state.iter().any(|mass| {
                    mass.duration_ms > endpoint.deadline_ms || mass.outcome != Outcome::Success
                })
            } else {
                let mut elapsed = 0u128;
                for mass in state {
                    elapsed += u128::from(mass.duration_ms);
                    if mass.outcome != Outcome::Success {
                        return true;
                    }
                }
                elapsed > u128::from(endpoint.deadline_ms)
            }
        },
        limits,
    )?;
    let latency_miss = joint_event_bounds(
        &pmfs,
        |state| {
            if parallel {
                state
                    .iter()
                    .any(|mass| mass.duration_ms > endpoint.deadline_ms)
            } else {
                let mut elapsed = 0u128;
                for mass in state {
                    elapsed += u128::from(mass.duration_ms);
                    if mass.outcome != Outcome::Success {
                        break;
                    }
                }
                elapsed > u128::from(endpoint.deadline_ms)
            }
        },
        limits,
    )?;
    let unsuccessful = joint_event_bounds(
        &pmfs,
        |state| state.iter().any(|mass| mass.outcome != Outcome::Success),
        limits,
    )?;
    Ok(EndpointBounds {
        deadline_miss,
        latency_miss,
        unsuccessful,
    })
}

/// Evaluates a root `parallel_all` using declared shared slowdown states.
/// Calls within one group are conditionally independent in each state; group
/// events remain unrestricted relative to other groups and are Frechet-bounded.
pub fn evaluate_resource_group_parallel_calls(
    endpoint_id: &EndpointId,
    endpoint: &EndpointSlo,
    graph: &ExecutionGraph,
    contracts: &ContractSet,
    limits: Limits,
) -> Result<EndpointBounds, AnalysisError> {
    let _scope =
        ENDPOINT_WORK.with(|counter| WorkScope(counter.replace(Some((0, limits.max_work)))));
    let root = graph
        .roots
        .get(endpoint_id)
        .ok_or_else(|| AnalysisError::MissingReference(format!("endpoint {endpoint_id}")))?;
    let root_node = graph
        .nodes
        .get(root)
        .ok_or_else(|| AnalysisError::MissingReference(root.to_string()))?;
    let Operation::ParallelAll { children } = &root_node.operation else {
        return Err(AnalysisError::Unsupported(
            "resource-group tier currently supports a root parallel_all of direct calls".into(),
        ));
    };
    if children.is_empty() {
        return Err(AnalysisError::Empty);
    }
    if children
        .len()
        .checked_add(1)
        .is_none_or(|count| count > limits.max_operations)
    {
        return Err(AnalysisError::WorkLimit);
    }
    let mut grouped_calls = BTreeMap::<
        tailcheck_ir::ResourceGroupId,
        Vec<&tailcheck_contracts::DependencyContract>,
    >::new();
    let mut calls_for_fallback = Vec::with_capacity(children.len());
    let mut has_multi_group_dependency = false;
    for child in children {
        let node = graph
            .nodes
            .get(child)
            .ok_or_else(|| AnalysisError::MissingReference(child.to_string()))?;
        let Operation::Call { contract } = &node.operation else {
            return Err(AnalysisError::Unsupported(
                "resource-group tier currently supports only direct calls under a root parallel_all".into(),
            ));
        };
        let contract = contracts
            .dependencies
            .get(contract)
            .ok_or_else(|| AnalysisError::MissingReference(contract.to_string()))?;
        if contract.slowdown_states.is_none() {
            return Err(AnalysisError::Unsupported(format!(
                "dependency {} has no resource-group slowdown model",
                contract.id
            )));
        }
        if !contract.conditional_independence {
            return Err(AnalysisError::Unsupported(format!(
                "dependency {} does not assert conditional independence within its resource group",
                contract.id
            )));
        }
        has_multi_group_dependency |= !contract.additional_resource_groups.is_empty();
        calls_for_fallback.push(contract);
        grouped_calls
            .entry(contract.resource_group.clone())
            .or_default()
            .push(contract);
    }

    if has_multi_group_dependency {
        let mut deadline_events = Vec::with_capacity(calls_for_fallback.len());
        let mut latency_events = Vec::with_capacity(calls_for_fallback.len());
        let mut failure_events = Vec::with_capacity(calls_for_fallback.len());
        for contract in calls_for_fallback {
            if contract.conditional_outcomes.is_empty() {
                return Err(AnalysisError::Unsupported(format!(
                    "dependency {} lacks joint slowdown-state conditional outcomes",
                    contract.id
                )));
            }
            let mut deadline = ProbabilityBounds {
                lower: 1.0,
                upper: 0.0,
            };
            let mut latency = deadline;
            let mut failure = deadline;
            for rows in contract.conditional_outcomes.values() {
                if rows.len() > limits.max_support || rows.len() > limits.max_intermediate {
                    return Err(AnalysisError::SupportLimit {
                        needed: rows.len(),
                        limit: limits.max_support.min(limits.max_intermediate),
                    });
                }
                charge_work(rows.len())?;
                let pmf = Pmf::new(
                    rows.iter()
                        .map(|outcome| Mass {
                            duration_ms: outcome.0,
                            probability: outcome.1,
                            outcome: outcome.2,
                        })
                        .collect(),
                )?;
                let event = pmf.deadline_miss(endpoint.deadline_ms);
                deadline.lower = deadline.lower.min(event.lower);
                deadline.upper = deadline.upper.max(event.upper);
                let event = pmf.latency_miss(endpoint.deadline_ms);
                latency.lower = latency.lower.min(event.lower);
                latency.upper = latency.upper.max(event.upper);
                let event = pmf.unsuccessful();
                failure.lower = failure.lower.min(event.lower);
                failure.upper = failure.upper.max(event.upper);
            }
            deadline_events.push(deadline);
            latency_events.push(latency);
            failure_events.push(failure);
        }
        return Ok(EndpointBounds {
            deadline_miss: frechet_union_bounds(&deadline_events)?,
            latency_miss: frechet_union_bounds(&latency_events)?,
            unsuccessful: frechet_union_bounds(&failure_events)?,
        });
    }

    let mut group_deadline = Vec::with_capacity(grouped_calls.len());
    let mut group_latency = Vec::with_capacity(grouped_calls.len());
    let mut group_failure = Vec::with_capacity(grouped_calls.len());
    for (group_id, calls) in grouped_calls {
        let states = calls[0]
            .slowdown_states
            .as_ref()
            .ok_or_else(|| AnalysisError::Unsupported("missing slowdown states".into()))?;
        if states.is_empty()
            || states.len() > 64
            || states.iter().any(|state| {
                !state.probability_min.is_finite()
                    || !state.probability_max.is_finite()
                    || state.probability_min < 0.0
                    || state.probability_min > state.probability_max
                    || state.probability_max > 1.0
            })
            || states
                .iter()
                .map(|state| state.probability_min)
                .sum::<f64>()
                > 1.0
            || states
                .iter()
                .map(|state| state.probability_max)
                .sum::<f64>()
                < 1.0
        {
            return Err(AnalysisError::InvalidProbability);
        }
        for contract in &calls[1..] {
            if contract.slowdown_states.as_ref() != Some(states) {
                return Err(AnalysisError::Unsupported(format!(
                    "inconsistent slowdown model in resource group {group_id}"
                )));
            }
        }
        let mut deadline_lower = 0.0f64;
        let mut deadline_upper = 0.0f64;
        let mut latency_lower = 0.0f64;
        let mut latency_upper = 0.0f64;
        let mut failure_lower = 0.0f64;
        let mut failure_upper = 0.0f64;
        let verification_margin = next_up((states.len() as f64 + 2.0) * 64.0 * f64::EPSILON);
        for state in states {
            let mut deadline_events = Vec::with_capacity(calls.len());
            let mut latency_events = Vec::with_capacity(calls.len());
            let mut failure_events = Vec::with_capacity(calls.len());
            for contract in &calls {
                let rows = contract
                    .conditional_outcomes
                    .get(&state.id)
                    .ok_or_else(|| {
                        AnalysisError::Unsupported(format!(
                            "dependency {} lacks conditional outcomes for state {}",
                            contract.id, state.id
                        ))
                    })?;
                if rows.len() > limits.max_support || rows.len() > limits.max_intermediate {
                    return Err(AnalysisError::SupportLimit {
                        needed: rows.len(),
                        limit: limits.max_support.min(limits.max_intermediate),
                    });
                }
                charge_work(rows.len())?;
                let pmf = Pmf::new(
                    rows.iter()
                        .map(|outcome| Mass {
                            duration_ms: outcome.0,
                            probability: outcome.1,
                            outcome: outcome.2,
                        })
                        .collect(),
                )?;
                deadline_events.push(pmf.deadline_miss(endpoint.deadline_ms));
                latency_events.push(pmf.latency_miss(endpoint.deadline_ms));
                failure_events.push(pmf.unsuccessful());
            }
            let deadline = independent_union_bounds(&deadline_events)?;
            let latency = independent_union_bounds(&latency_events)?;
            let failure = independent_union_bounds(&failure_events)?;
            let state_lower = (state.probability_min - verification_margin).max(0.0);
            let state_upper = (state.probability_max + verification_margin).min(1.0);
            deadline_lower = next_down(deadline_lower + state_lower * deadline.lower).max(0.0);
            deadline_upper = next_up(deadline_upper + state_upper * deadline.upper).min(1.0);
            latency_lower = next_down(latency_lower + state_lower * latency.lower).max(0.0);
            latency_upper = next_up(latency_upper + state_upper * latency.upper).min(1.0);
            failure_lower = next_down(failure_lower + state_lower * failure.lower).max(0.0);
            failure_upper = next_up(failure_upper + state_upper * failure.upper).min(1.0);
        }
        let mixture_margin = next_up(verification_margin * states.len() as f64);
        group_deadline.push(ProbabilityBounds {
            lower: (deadline_lower - mixture_margin).max(0.0),
            upper: (deadline_upper + mixture_margin).min(1.0),
        });
        group_latency.push(ProbabilityBounds {
            lower: (latency_lower - mixture_margin).max(0.0),
            upper: (latency_upper + mixture_margin).min(1.0),
        });
        group_failure.push(ProbabilityBounds {
            lower: (failure_lower - mixture_margin).max(0.0),
            upper: (failure_upper + mixture_margin).min(1.0),
        });
    }
    let union = |events: &[ProbabilityBounds]| -> Result<ProbabilityBounds, AnalysisError> {
        if events.is_empty() {
            return Err(AnalysisError::Empty);
        }
        let lower = events.iter().map(|event| event.lower).fold(0.0, f64::max);
        let upper = events
            .iter()
            .fold(0.0, |sum, event| next_up(sum + event.upper).min(1.0));
        Ok(ProbabilityBounds { lower, upper })
    };
    Ok(EndpointBounds {
        deadline_miss: union(&group_deadline)?,
        latency_miss: union(&group_latency)?,
        unsuccessful: union(&group_failure)?,
    })
}

fn independent_union_bounds(
    events: &[ProbabilityBounds],
) -> Result<ProbabilityBounds, AnalysisError> {
    if events.is_empty() {
        return Err(AnalysisError::Empty);
    }
    let mut none_lower = 1.0;
    let mut none_upper = 1.0;
    for event in events {
        if !event.lower.is_finite()
            || !event.upper.is_finite()
            || event.lower < 0.0
            || event.lower > event.upper
            || event.upper > 1.0
        {
            return Err(AnalysisError::InvalidProbability);
        }
        none_lower = next_down(none_lower * next_down(1.0 - event.upper)).max(0.0);
        none_upper = next_up(none_upper * next_up(1.0 - event.lower)).min(1.0);
    }
    Ok(ProbabilityBounds {
        lower: next_down(1.0 - none_upper).max(0.0),
        upper: next_up(1.0 - none_lower).min(1.0),
    })
}

/// Computes conservative bounds for the union of events with bounded marginals.
pub fn frechet_union_bounds(
    events: &[ProbabilityBounds],
) -> Result<ProbabilityBounds, AnalysisError> {
    if events.is_empty() {
        return Err(AnalysisError::Empty);
    }
    let mut lower: f64 = 0.0;
    let mut upper: f64 = 0.0;
    for event in events {
        if !event.lower.is_finite()
            || !event.upper.is_finite()
            || event.lower < 0.0
            || event.lower > event.upper
            || event.upper > 1.0
        {
            return Err(AnalysisError::InvalidProbability);
        }
        lower = lower.max(event.lower);
        upper = next_up(upper + event.upper).min(1.0);
    }
    Ok(ProbabilityBounds { lower, upper })
}

/// Optimizes a Boolean endpoint event over all joint laws with the supplied
/// finite marginals. The reported interval comes from independently checked
/// dual feasible solutions; an unverified solver result is never returned.
fn joint_event_bounds(
    pmfs: &[Pmf],
    event_by_state: impl Fn(&[Mass]) -> bool,
    limits: Limits,
) -> Result<ProbabilityBounds, AnalysisError> {
    if pmfs.is_empty() {
        return Err(AnalysisError::Empty);
    }
    let mut state_count = 1usize;
    for pmf in pmfs {
        if pmf.masses.is_empty() {
            return Err(AnalysisError::Empty);
        }
        state_count = state_count
            .checked_mul(pmf.masses.len())
            .ok_or(AnalysisError::WorkLimit)?;
        if state_count > limits.max_joint_states {
            return Err(AnalysisError::SupportLimit {
                needed: state_count,
                limit: limits.max_joint_states,
            });
        }
    }
    let marginal_rows = pmfs.iter().try_fold(0usize, |total, pmf| {
        total
            .checked_add(pmf.masses.len().saturating_sub(1))
            .ok_or(AnalysisError::WorkLimit)
    })?;
    let row_count = 1usize
        .checked_add(marginal_rows)
        .ok_or(AnalysisError::WorkLimit)?;
    let model_work = state_count
        .checked_mul(row_count)
        .ok_or(AnalysisError::WorkLimit)?;
    let total_work = model_work.checked_mul(6).ok_or(AnalysisError::WorkLimit)?;
    if total_work > limits.max_work {
        return Err(AnalysisError::WorkLimit);
    }
    charge_work(total_work)?;

    let mut rhs = Vec::with_capacity(row_count);
    rhs.push(1.0);
    let mut probability_uncertainty = 0.0f64;
    for pmf in pmfs {
        let total = pmf.masses.iter().map(|mass| mass.probability).sum::<f64>();
        if !total.is_finite() || total <= 0.0 {
            return Err(AnalysisError::InvalidProbability);
        }
        let mut marginals = pmf
            .masses
            .iter()
            .map(|mass| mass.probability / total)
            .collect::<Vec<_>>();
        let last = marginals.len() - 1;
        marginals[last] = 1.0 - marginals[..last].iter().sum::<f64>();
        if !marginals[last].is_finite() || !(0.0..=1.0).contains(&marginals[last]) {
            return Err(AnalysisError::InvalidProbability);
        }
        for (index, _) in pmf.masses.iter().enumerate() {
            let nominal = marginals[index];
            let bounds = pmf.probability_bounds[index];
            probability_uncertainty = next_up(
                probability_uncertainty
                    + (nominal - bounds.lower)
                        .abs()
                        .max((bounds.upper - nominal).abs()),
            );
        }
        rhs.extend(marginals.iter().take(last).copied());
    }
    let mut objectives = Vec::with_capacity(state_count);

    let mut row_offsets = Vec::with_capacity(pmfs.len());
    let mut offset = 1usize;
    for pmf in pmfs {
        row_offsets.push(offset);
        offset = offset
            .checked_add(pmf.masses.len().saturating_sub(1))
            .ok_or(AnalysisError::WorkLimit)?;
    }
    for mut state in 0..state_count {
        let mut selected = Vec::with_capacity(pmfs.len());
        for pmf in pmfs {
            let index = state % pmf.masses.len();
            state /= pmf.masses.len();
            selected.push(pmf.masses[index]);
        }
        objectives.push(f64::from(event_by_state(&selected)));
    }

    let lower = certified_joint_bound(pmfs, &rhs, &row_offsets, &objectives, false)?;
    let upper = certified_joint_bound(pmfs, &rhs, &row_offsets, &objectives, true)?;
    let lower = (lower - probability_uncertainty).max(0.0);
    let upper = (upper + probability_uncertainty).min(1.0);
    if lower > upper {
        return Err(AnalysisError::InvalidProbability);
    }
    Ok(ProbabilityBounds { lower, upper })
}

fn certified_joint_bound(
    pmfs: &[Pmf],
    rhs: &[f64],
    row_offsets: &[usize],
    objectives: &[f64],
    maximize_event: bool,
) -> Result<f64, AnalysisError> {
    // The dual has one free variable per normalization/marginal equality.
    let direction = if maximize_event {
        OptimizationDirection::Minimize
    } else {
        OptimizationDirection::Maximize
    };
    let mut problem = Problem::new(direction);
    problem.set_time_limit(Duration::from_millis(100));
    let dual = rhs
        .iter()
        .map(|value| problem.add_var(*value, (f64::NEG_INFINITY, f64::INFINITY)))
        .collect::<Vec<_>>();
    let mut state_count = 1usize;
    for pmf in pmfs {
        state_count = state_count
            .checked_mul(pmf.masses.len())
            .ok_or(AnalysisError::WorkLimit)?;
    }
    for (state_id, event_value) in objectives.iter().enumerate() {
        let mut state = state_id;
        // Each atom constraint contains the normalization dual plus at most
        // one selected marginal per call; rhs may include every support row.
        let mut terms = Vec::with_capacity(pmfs.len().saturating_add(1));
        terms.push((dual[0], 1.0));
        for (call_index, pmf) in pmfs.iter().enumerate() {
            let outcome_index = state % pmf.masses.len();
            state /= pmf.masses.len();
            if outcome_index + 1 < pmf.masses.len() {
                terms.push((dual[row_offsets[call_index] + outcome_index], 1.0));
            }
        }
        let (comparison, value) = if maximize_event {
            (ComparisonOp::Ge, *event_value)
        } else {
            (ComparisonOp::Le, *event_value)
        };
        problem.add_constraint(terms, comparison, value);
    }
    let outcome = problem.solve().map_err(|error| {
        AnalysisError::Unsupported(format!("joint LP did not solve: {error:?}"))
    })?;
    let solution = outcome
        .into_solution()
        .map_err(|_| AnalysisError::Unsupported("joint LP was interrupted".into()))?;
    if solution.status() != SolutionStatus::Optimal {
        return Err(AnalysisError::Unsupported(
            "joint LP optimality was not proven".into(),
        ));
    }

    let dual_values = dual
        .iter()
        .map(|var| solution.var_value_raw(*var))
        .collect::<Vec<_>>();
    if dual_values.iter().any(|value| !value.is_finite()) {
        return Err(AnalysisError::Unsupported(
            "joint LP returned a non-finite certificate".into(),
        ));
    }

    // Enclose every dual left-hand-side sum with outward-rounded interval
    // arithmetic. A heuristic `n * EPSILON` margin can understate the true
    // accumulated error, especially for long sums and cancellation.
    let mut max_violation = 0.0f64;
    for (state_id, event_value) in objectives.iter().enumerate() {
        let mut state = state_id;
        let mut lhs_lower = dual_values[0];
        let mut lhs_upper = dual_values[0];
        for (call_index, pmf) in pmfs.iter().enumerate() {
            let outcome_index = state % pmf.masses.len();
            state /= pmf.masses.len();
            if outcome_index + 1 < pmf.masses.len() {
                let term = dual_values[row_offsets[call_index] + outcome_index];
                lhs_lower = next_down(lhs_lower + term);
                lhs_upper = next_up(lhs_upper + term);
            }
        }
        if !lhs_lower.is_finite() || !lhs_upper.is_finite() {
            return Err(AnalysisError::Unsupported(
                "joint LP certificate overflowed".into(),
            ));
        }
        let violation_upper = if maximize_event {
            if lhs_lower >= *event_value {
                0.0
            } else {
                next_up(*event_value - lhs_lower)
            }
        } else {
            if lhs_upper <= *event_value {
                0.0
            } else {
                next_up(lhs_upper - *event_value)
            }
        };
        max_violation = next_up(max_violation.max(violation_upper));
    }
    let mut objective_lower = 0.0f64;
    let mut objective_upper = 0.0f64;
    for (coefficient, value) in rhs.iter().zip(&dual_values) {
        let product = coefficient * value;
        if !product.is_finite() {
            return Err(AnalysisError::Unsupported(
                "joint LP certificate objective overflowed".into(),
            ));
        }
        objective_lower = next_down(objective_lower + next_down(product));
        objective_upper = next_up(objective_upper + next_up(product));
    }
    if !objective_lower.is_finite() || !objective_upper.is_finite() {
        return Err(AnalysisError::Unsupported(
            "joint LP certificate objective overflowed".into(),
        ));
    }
    let bound = if maximize_event {
        next_up(objective_upper + max_violation).min(1.0)
    } else {
        next_down(objective_lower - max_violation).max(0.0)
    };
    if !bound.is_finite() {
        return Err(AnalysisError::Unsupported(
            "joint LP certificate was not finite".into(),
        ));
    }
    Ok(bound)
}

fn evaluate_node(
    id: &NodeId,
    graph: &ExecutionGraph,
    contracts: &ContractSet,
    limits: Limits,
    depth: usize,
    operations: &mut usize,
    condition_choice: Option<(&str, bool)>,
) -> Result<Pmf, AnalysisError> {
    *operations = operations.checked_add(1).ok_or(AnalysisError::WorkLimit)?;
    if depth > 128 || *operations > limits.max_operations {
        return Err(AnalysisError::WorkLimit);
    }
    let node = graph
        .nodes
        .get(id)
        .ok_or_else(|| AnalysisError::MissingReference(id.to_string()))?;
    match &node.operation {
        Operation::Call { contract } => {
            let d = contracts
                .dependencies
                .get(contract)
                .ok_or_else(|| AnalysisError::MissingReference(contract.to_string()))?;
            if d.outcomes.len() > limits.max_support || d.outcomes.len() > limits.max_intermediate {
                return Err(AnalysisError::SupportLimit {
                    needed: d.outcomes.len(),
                    limit: limits.max_support.min(limits.max_intermediate),
                });
            }
            if d.outcomes.len() > limits.max_work {
                return Err(AnalysisError::WorkLimit);
            }
            charge_work(d.outcomes.len())?;
            Pmf::new(
                d.outcomes
                    .iter()
                    .map(|o| Mass {
                        duration_ms: o.0,
                        outcome: o.2,
                        probability: o.1,
                    })
                    .collect(),
            )
        }
        Operation::Sequential { children } => fold_children(
            children,
            graph,
            contracts,
            limits,
            depth,
            Completion::Sequential,
            operations,
            condition_choice,
        ),
        Operation::ParallelAll { children } => fold_children(
            children,
            graph,
            contracts,
            limits,
            depth,
            Completion::ParallelAll,
            operations,
            condition_choice,
        ),
        Operation::Repeat { count, mode, body } => {
            let child = evaluate_node(
                body,
                graph,
                contracts,
                limits,
                depth + 1,
                operations,
                condition_choice,
            )?;
            match count {
                CountSpec::Fixed { value } => {
                    if *value as usize > limits.max_work {
                        return Err(AnalysisError::WorkLimit);
                    }
                    repeat_pmf(child, *value, *mode, limits)
                }
                CountSpec::Distribution { points } => {
                    if points.len() > limits.max_work {
                        return Err(AnalysisError::WorkLimit);
                    }
                    let mut arms = Vec::new();
                    for p in points {
                        arms.push((
                            p.probability,
                            repeat_pmf(child.clone(), p.count, *mode, limits)?,
                        ));
                    }
                    mix_pmfs(arms, limits)
                }
                CountSpec::BoundedUnknown { .. } => Err(AnalysisError::Unsupported(
                    "bounded unknown repeat count has no probability law".into(),
                )),
            }
        }
        Operation::Branch { condition, yes, no } => {
            let probability_yes = *graph
                .conditions
                .get(condition)
                .ok_or_else(|| AnalysisError::MissingReference(format!("condition {condition}")))?;
            if let Some((assigned_condition, choose_yes)) = condition_choice {
                if assigned_condition != condition {
                    return Err(AnalysisError::Unsupported(
                        "multiple branch conditions require a joint condition model".into(),
                    ));
                }
                return evaluate_node(
                    if choose_yes { yes } else { no },
                    graph,
                    contracts,
                    limits,
                    depth + 1,
                    operations,
                    condition_choice,
                );
            }
            mix_pmfs(
                vec![
                    (
                        probability_yes,
                        evaluate_node(
                            yes,
                            graph,
                            contracts,
                            limits,
                            depth + 1,
                            operations,
                            condition_choice,
                        )?,
                    ),
                    (
                        1.0 - probability_yes,
                        evaluate_node(
                            no,
                            graph,
                            contracts,
                            limits,
                            depth + 1,
                            operations,
                            condition_choice,
                        )?,
                    ),
                ],
                limits,
            )
        }
        Operation::Mixture { arms } => {
            if arms.len() > limits.max_work {
                return Err(AnalysisError::WorkLimit);
            }
            let mut pmfs = Vec::new();
            for a in arms {
                pmfs.push((
                    a.probability,
                    evaluate_node(
                        &a.node,
                        graph,
                        contracts,
                        limits,
                        depth + 1,
                        operations,
                        condition_choice,
                    )?,
                ));
            }
            mix_pmfs(pmfs, limits)
        }
        Operation::Timeout {
            deadline_ms,
            body,
            cancel,
        } => {
            let inner = evaluate_node(
                body,
                graph,
                contracts,
                limits,
                depth + 1,
                operations,
                condition_choice,
            )?;
            if *cancel == CancelPolicy::Continue {
                return Err(AnalysisError::Unsupported(
                    "timeout with continuing work has unmodeled downstream effects".into(),
                ));
            }
            let mut merged = BTreeMap::new();
            for (m, bounds) in inner.masses.into_iter().zip(inner.probability_bounds) {
                let key = if m.duration_ms > *deadline_ms {
                    (*deadline_ms, Outcome::Timeout)
                } else {
                    (m.duration_ms, m.outcome)
                };
                add_mass_bounds(&mut merged, key, bounds);
            }
            Pmf::from_bounds(merged)
        }
        Operation::Retry {
            max_attempts,
            backoff_ms,
            retryable_outcomes,
            global_deadline_ms,
            body,
        } => {
            let inner = evaluate_node(
                body,
                graph,
                contracts,
                limits,
                depth + 1,
                operations,
                condition_choice,
            )?;
            retry_pmf(
                inner,
                *max_attempts,
                *backoff_ms,
                retryable_outcomes,
                *global_deadline_ms,
                limits,
            )
        }
        Operation::Hedge {
            delay_ms,
            primary,
            backup,
            cancel,
        } => {
            let a = evaluate_node(
                primary,
                graph,
                contracts,
                limits,
                depth + 1,
                operations,
                condition_choice,
            )?;
            let b = evaluate_node(
                backup,
                graph,
                contracts,
                limits,
                depth + 1,
                operations,
                condition_choice,
            )?;
            hedge_pmf(&a, &b, *delay_ms, *cancel, limits)
        }
        Operation::Unknown { reason } => Err(AnalysisError::Unsupported(reason.clone())),
    }
}

fn retry_pmf(
    body: Pmf,
    max_attempts: u32,
    backoff: u64,
    retryable: &[Outcome],
    deadline: Option<u64>,
    limits: Limits,
) -> Result<Pmf, AnalysisError> {
    if max_attempts == 0 {
        return Err(AnalysisError::Unsupported(
            "retry attempt count must be positive".into(),
        ));
    }
    if retryable.is_empty() || retryable.iter().any(|o| *o != Outcome::RetryableError) {
        return Err(AnalysisError::Unsupported(
            "only retryable_error may trigger a retry".into(),
        ));
    }
    if max_attempts as usize > limits.max_work {
        return Err(AnalysisError::WorkLimit);
    }
    #[derive(Clone, Copy)]
    struct State {
        duration: u64,
        outcome: Outcome,
        p: ProbabilityBounds,
        active: bool,
        initial: bool,
    }
    let mut states = vec![State {
        duration: 0,
        outcome: Outcome::Success,
        p: ProbabilityBounds {
            lower: 1.0,
            upper: 1.0,
        },
        active: true,
        initial: true,
    }];
    for attempt in 0..max_attempts {
        let mut next = BTreeMap::<(u64, Outcome, bool, bool), ProbabilityBounds>::new();
        for state in states {
            if !state.active {
                let key = (state.duration, state.outcome, false, state.initial);
                let limit = limits.max_support.min(limits.max_intermediate);
                if !next.contains_key(&key) && next.len() >= limit {
                    return Err(AnalysisError::SupportLimit {
                        needed: next.len() + 1,
                        limit,
                    });
                }
                add_mass_bounds(&mut next, key, state.p);
                continue;
            }
            if body.masses.len() > limits.max_work {
                return Err(AnalysisError::WorkLimit);
            }
            charge_work(body.masses.len())?;
            let pause = if state.initial { 0 } else { backoff };
            for (i, m) in body.masses.iter().enumerate() {
                let elapsed = state
                    .duration
                    .checked_add(pause)
                    .and_then(|x| x.checked_add(m.duration_ms))
                    .ok_or(AnalysisError::WorkLimit)?;
                let (duration, outcome) = if deadline.is_some_and(|d| elapsed > d) {
                    (deadline.unwrap_or(0), Outcome::Timeout)
                } else {
                    (elapsed, m.outcome)
                };
                let active = attempt + 1 < max_attempts && retryable.contains(&outcome);
                let key = (duration, outcome, active, false);
                let needed = next
                    .len()
                    .checked_add(usize::from(!next.contains_key(&key)))
                    .ok_or(AnalysisError::WorkLimit)?;
                let limit = limits.max_support.min(limits.max_intermediate);
                if needed > limit {
                    return Err(AnalysisError::SupportLimit { needed, limit });
                }
                add_mass_bounds(
                    &mut next,
                    key,
                    mul_bounds(state.p, body.probability_bounds[i]),
                );
            }
        }
        states = next
            .into_iter()
            .map(|((duration, outcome, active, initial), p)| State {
                duration,
                outcome,
                p,
                active,
                initial,
            })
            .collect();
    }
    let mut merged = BTreeMap::new();
    for state in states {
        add_mass_bounds(&mut merged, (state.duration, state.outcome), state.p);
    }
    Pmf::from_bounds(merged)
}

fn hedge_pmf(
    primary: &Pmf,
    backup: &Pmf,
    delay: u64,
    cancel: CancelPolicy,
    limits: Limits,
) -> Result<Pmf, AnalysisError> {
    if cancel == CancelPolicy::Continue {
        return Err(AnalysisError::Unsupported("a continuing hedge leaves background work whose load is outside the endpoint latency PMF".into()));
    }
    let needed = primary
        .masses
        .len()
        .checked_mul(backup.masses.len())
        .ok_or(AnalysisError::WorkLimit)?;
    if needed > limits.max_work {
        return Err(AnalysisError::WorkLimit);
    }
    if needed > limits.max_support {
        return Err(AnalysisError::SupportLimit {
            needed,
            limit: limits.max_support,
        });
    }
    if needed > limits.max_intermediate {
        return Err(AnalysisError::SupportLimit {
            needed,
            limit: limits.max_intermediate,
        });
    }
    charge_work(needed)?;
    let mut merged = BTreeMap::new();
    for (i, a) in primary.masses.iter().enumerate() {
        for (j, b) in backup.masses.iter().enumerate() {
            let backup_end = delay
                .checked_add(b.duration_ms)
                .ok_or(AnalysisError::WorkLimit)?;
            let (duration, outcome) =
                if a.outcome == Outcome::Success && b.outcome == Outcome::Success {
                    if a.duration_ms <= backup_end {
                        (a.duration_ms, Outcome::Success)
                    } else {
                        (backup_end, Outcome::Success)
                    }
                } else if a.outcome == Outcome::Success {
                    (a.duration_ms, Outcome::Success)
                } else if b.outcome == Outcome::Success {
                    (backup_end, Outcome::Success)
                } else {
                    (
                        a.duration_ms.max(backup_end),
                        combine_outcome(a.outcome, b.outcome),
                    )
                };
            add_mass_bounds(
                &mut merged,
                (duration, outcome),
                mul_bounds(primary.probability_bounds[i], backup.probability_bounds[j]),
            );
        }
    }
    Pmf::from_bounds(merged)
}

#[allow(clippy::too_many_arguments)]
fn fold_children(
    children: &[NodeId],
    graph: &ExecutionGraph,
    contracts: &ContractSet,
    limits: Limits,
    depth: usize,
    mode: Completion,
    operations: &mut usize,
    condition_choice: Option<(&str, bool)>,
) -> Result<Pmf, AnalysisError> {
    let mut iter = children.iter();
    let first = iter.next().ok_or(AnalysisError::Empty)?;
    let mut current = evaluate_node(
        first,
        graph,
        contracts,
        limits,
        depth + 1,
        operations,
        condition_choice,
    )?;
    for id in iter {
        if mode == Completion::Sequential
            && current
                .masses
                .iter()
                .all(|mass| mass.outcome != Outcome::Success)
        {
            break;
        }
        let next = evaluate_node(
            id,
            graph,
            contracts,
            limits,
            depth + 1,
            operations,
            condition_choice,
        )?;
        current = current.compose(&next, mode, Some(Dependence::Independent), limits)?;
    }
    Ok(current)
}
fn repeat_pmf(
    child: Pmf,
    count: u32,
    mode: RepeatMode,
    limits: Limits,
) -> Result<Pmf, AnalysisError> {
    let mut current = Pmf::new(vec![Mass {
        duration_ms: 0,
        outcome: Outcome::Success,
        probability: 1.0,
    }])?;
    let completion = match mode {
        RepeatMode::Serial => Completion::Sequential,
        RepeatMode::ParallelAll => Completion::ParallelAll,
    };
    for _ in 0..count {
        current = current.compose(&child, completion, Some(Dependence::Independent), limits)?;
    }
    Ok(current)
}
fn mix_pmfs(arms: Vec<(f64, Pmf)>, limits: Limits) -> Result<Pmf, AnalysisError> {
    if arms.is_empty() {
        return Err(AnalysisError::Empty);
    }
    let mut diagnostic_total = 0.0;
    for (weight, _) in &arms {
        if !weight.is_finite() || !(0.0..=1.0).contains(weight) {
            return Err(AnalysisError::InvalidProbability);
        }
        diagnostic_total += *weight;
    }
    if !has_normalized_probability_mass(arms.iter().map(|(weight, _)| *weight)) {
        return Err(AnalysisError::InvalidMass(diagnostic_total));
    }
    let mut merged = BTreeMap::new();
    let mut support = 0usize;
    for (weight, pmf) in arms {
        if pmf.masses.len() > limits.max_work {
            return Err(AnalysisError::WorkLimit);
        }
        support = support
            .checked_add(pmf.masses.len())
            .ok_or(AnalysisError::WorkLimit)?;
        if support > limits.max_support {
            return Err(AnalysisError::SupportLimit {
                needed: support,
                limit: limits.max_support,
            });
        }
        if support > limits.max_intermediate {
            return Err(AnalysisError::SupportLimit {
                needed: support,
                limit: limits.max_intermediate,
            });
        }
        if support > limits.max_work {
            return Err(AnalysisError::WorkLimit);
        }
        charge_work(pmf.masses.len())?;
        if weight == 0.0 {
            continue;
        }
        let factor = input_bounds(weight);
        for (i, mass) in pmf.masses.iter().enumerate() {
            add_mass_bounds(
                &mut merged,
                (mass.duration_ms, mass.outcome),
                mul_bounds(pmf.probability_bounds[i], factor),
            );
        }
    }
    Pmf::from_bounds(merged)
}
fn combine_outcome(a: Outcome, b: Outcome) -> Outcome {
    use Outcome::*;
    if a == TerminalError || b == TerminalError {
        TerminalError
    } else if a == Timeout || b == Timeout {
        Timeout
    } else if a == Cancelled || b == Cancelled {
        Cancelled
    } else if a == RetryableError || b == RetryableError {
        RetryableError
    } else {
        Success
    }
}
fn next_up(x: f64) -> f64 {
    if x.is_nan() || x == f64::INFINITY {
        return x;
    }
    if x == 0.0 {
        return f64::from_bits(1);
    }
    let b = x.to_bits();
    f64::from_bits(if x > 0.0 { b + 1 } else { b - 1 })
}
fn next_down(x: f64) -> f64 {
    if x.is_nan() || x == f64::NEG_INFINITY {
        return x;
    }
    if x == 0.0 {
        return -f64::from_bits(1);
    }
    let b = x.to_bits();
    f64::from_bits(if x > 0.0 { b - 1 } else { b + 1 })
}

#[cfg(test)]
mod tests {
    use super::*;
    type ExactDistribution = BTreeMap<(u64, Outcome), f64>;

    fn pmf(masses: Vec<Mass>) -> Pmf {
        Pmf::new(masses).unwrap()
    }

    fn evaluate_manual_graph(
        root: NodeId,
        nodes: BTreeMap<NodeId, tailcheck_ir::Node>,
        limits: Limits,
    ) -> Result<(Pmf, ProbabilityBounds), AnalysisError> {
        let endpoint = EndpointId::new("resource_limit_endpoint").unwrap();
        let workload = tailcheck_ir::WorkloadId::new("resource_limit_workload").unwrap();
        let graph = ExecutionGraph {
            roots: BTreeMap::from([(endpoint.clone(), root)]),
            nodes,
            conditions: BTreeMap::new(),
            edges: vec![],
            dependency_uses: vec![],
        };
        let contracts = ContractSet {
            workloads: BTreeMap::new(),
            resource_groups: BTreeMap::new(),
            dependencies: BTreeMap::new(),
            endpoints: BTreeMap::new(),
        };
        evaluate_endpoint(
            &endpoint,
            &EndpointSlo {
                workload,
                deadline_ms: 10,
                max_miss_probability: 0.1,
            },
            &graph,
            &contracts,
            Some(Dependence::Independent),
            limits,
        )
    }

    fn evaluate_manual_unrestricted(
        root: NodeId,
        nodes: BTreeMap<NodeId, tailcheck_ir::Node>,
        dependencies: BTreeMap<tailcheck_ir::DependencyId, tailcheck_contracts::DependencyContract>,
        limits: Limits,
    ) -> Result<EndpointBounds, AnalysisError> {
        let endpoint = EndpointId::new("unrestricted_endpoint").unwrap();
        let workload = tailcheck_ir::WorkloadId::new("unrestricted_workload").unwrap();
        let graph = ExecutionGraph {
            roots: BTreeMap::from([(endpoint.clone(), root)]),
            nodes,
            conditions: BTreeMap::new(),
            edges: vec![],
            dependency_uses: vec![],
        };
        let contracts = ContractSet {
            workloads: BTreeMap::new(),
            resource_groups: BTreeMap::new(),
            dependencies,
            endpoints: BTreeMap::new(),
        };
        evaluate_unrestricted_direct_calls(
            &endpoint,
            &EndpointSlo {
                workload,
                deadline_ms: 10,
                max_miss_probability: 0.01,
            },
            &graph,
            &contracts,
            limits,
        )
    }

    fn synthetic_contract(
        id: &str,
        outcomes: Vec<(u64, f64, Outcome)>,
    ) -> tailcheck_contracts::DependencyContract {
        use tailcheck_contracts::{DependencyContract, LoadRange, MeasurementMetadata, Provenance};
        DependencyContract {
            id: tailcheck_ir::DependencyId::new(id).unwrap(),
            workload: tailcheck_ir::WorkloadId::new("unrestricted_workload").unwrap(),
            load_rps: 1.0,
            load_range: LoadRange {
                min_rps: 1.0,
                max_rps: 1.0,
            },
            load_assumptions: None,
            resource_group: tailcheck_ir::ResourceGroupId::new("group").unwrap(),
            additional_resource_groups: Vec::new(),
            additional_slowdown_states: BTreeMap::new(),
            slowdown_states: None,
            conditional_independence: false,
            conditional_outcomes: BTreeMap::new(),
            provenance: Provenance::Synthetic {
                source: "unit test".into(),
            },
            measurement: MeasurementMetadata {
                window: "unit test".into(),
                sample_count: 0,
                observed_load: LoadRange {
                    min_rps: 1.0,
                    max_rps: 1.0,
                },
                expires_at: None,
            },
            outcomes: outcomes
                .into_iter()
                .map(|(duration, probability, outcome)| {
                    tailcheck_contracts::OutcomePoint(duration, probability, outcome)
                })
                .collect(),
        }
    }

    // Small reference model: enumerate raw atoms and aggregate exact f64 fixture weights.
    // It deliberately does not call Pmf constructors, composition, mixing, or retry helpers.
    fn oracle_add(distribution: &mut ExactDistribution, key: (u64, Outcome), p: f64) {
        *distribution.entry(key).or_insert(0.0) += p;
    }

    fn oracle_atoms(masses: &[Mass]) -> ExactDistribution {
        let mut result = ExactDistribution::new();
        for mass in masses {
            oracle_add(
                &mut result,
                (mass.duration_ms, mass.outcome),
                mass.probability,
            );
        }
        result
    }

    fn oracle_outcome(a: Outcome, b: Outcome) -> Outcome {
        use Outcome::*;
        match (a, b) {
            (TerminalError, _) | (_, TerminalError) => TerminalError,
            (Timeout, _) | (_, Timeout) => Timeout,
            (Cancelled, _) | (_, Cancelled) => Cancelled,
            (RetryableError, _) | (_, RetryableError) => RetryableError,
            _ => Success,
        }
    }

    fn oracle_compose(
        left: &ExactDistribution,
        right: &ExactDistribution,
        mode: Completion,
    ) -> ExactDistribution {
        let mut result = ExactDistribution::new();
        for (&(left_ms, left_outcome), &left_p) in left {
            if mode == Completion::Sequential && left_outcome != Outcome::Success {
                oracle_add(&mut result, (left_ms, left_outcome), left_p);
                continue;
            }
            for (&(right_ms, right_outcome), &right_p) in right {
                let duration = match mode {
                    Completion::Sequential => left_ms + right_ms,
                    Completion::ParallelAll => left_ms.max(right_ms),
                };
                oracle_add(
                    &mut result,
                    (duration, oracle_outcome(left_outcome, right_outcome)),
                    left_p * right_p,
                );
            }
        }
        result
    }

    fn oracle_mix(arms: &[(f64, ExactDistribution)]) -> ExactDistribution {
        let mut result = ExactDistribution::new();
        for (weight, distribution) in arms {
            for (&key, &probability) in distribution {
                oracle_add(&mut result, key, weight * probability);
            }
        }
        result
    }

    fn oracle_repeat(child: &ExactDistribution, count: u32, mode: Completion) -> ExactDistribution {
        let mut current = BTreeMap::from([((0, Outcome::Success), 1.0)]);
        for _ in 0..count {
            current = oracle_compose(&current, child, mode);
        }
        current
    }

    fn oracle_retry(
        body: &ExactDistribution,
        max_attempts: u32,
        backoff: u64,
        deadline: Option<u64>,
    ) -> ExactDistribution {
        let mut states = vec![(0u64, Outcome::Success, 1.0, true)];
        for attempt in 0..max_attempts {
            let mut next = BTreeMap::<(u64, Outcome, bool), f64>::new();
            for (duration, outcome, probability, active) in states {
                if !active {
                    *next.entry((duration, outcome, false)).or_insert(0.0) += probability;
                    continue;
                }
                let pause = if attempt == 0 { 0 } else { backoff };
                for (&(body_ms, body_outcome), &body_p) in body {
                    let elapsed = duration + pause + body_ms;
                    let (duration, outcome) = if deadline.is_some_and(|limit| elapsed > limit) {
                        (deadline.unwrap(), Outcome::Timeout)
                    } else {
                        (elapsed, body_outcome)
                    };
                    let retry = attempt + 1 < max_attempts && outcome == Outcome::RetryableError;
                    *next.entry((duration, outcome, retry)).or_insert(0.0) += probability * body_p;
                }
            }
            states = next
                .into_iter()
                .map(|((duration, outcome, active), p)| (duration, outcome, p, active))
                .collect();
        }
        let mut result = ExactDistribution::new();
        for (duration, outcome, probability, _) in states {
            oracle_add(&mut result, (duration, outcome), probability);
        }
        result
    }

    fn oracle_timeout(body: &ExactDistribution, deadline: u64) -> ExactDistribution {
        let mut result = ExactDistribution::new();
        for (&(duration, outcome), &probability) in body {
            let key = if duration > deadline {
                (deadline, Outcome::Timeout)
            } else {
                (duration, outcome)
            };
            oracle_add(&mut result, key, probability);
        }
        result
    }

    fn oracle_hedge(
        primary: &ExactDistribution,
        backup: &ExactDistribution,
        delay: u64,
    ) -> ExactDistribution {
        let mut result = ExactDistribution::new();
        for (&(primary_ms, primary_outcome), &primary_p) in primary {
            for (&(backup_ms, backup_outcome), &backup_p) in backup {
                let backup_end = delay + backup_ms;
                let (duration, outcome) = match (
                    primary_outcome == Outcome::Success,
                    backup_outcome == Outcome::Success,
                ) {
                    (true, true) => (primary_ms.min(backup_end), Outcome::Success),
                    (true, false) => (primary_ms, Outcome::Success),
                    (false, true) => (backup_end, Outcome::Success),
                    (false, false) => (
                        primary_ms.max(backup_end),
                        oracle_outcome(primary_outcome, backup_outcome),
                    ),
                };
                oracle_add(&mut result, (duration, outcome), primary_p * backup_p);
            }
        }
        result
    }

    fn assert_oracle_encloses(actual: &Pmf, expected: &ExactDistribution) {
        assert_eq!(actual.masses.len(), expected.len());
        for (mass, bounds) in actual.masses.iter().zip(&actual.probability_bounds) {
            let key = (mass.duration_ms, mass.outcome);
            let exact = expected
                .get(&key)
                .unwrap_or_else(|| panic!("unexpected atom {key:?}"));
            assert!(
                bounds.lower <= *exact && *exact <= bounds.upper,
                "{key:?}: {bounds:?} does not enclose {exact}"
            );
        }
    }
    #[test]
    fn terminal_and_cancelled_outcomes_cannot_trigger_retries() {
        let body = pmf(vec![Mass {
            duration_ms: 1,
            outcome: Outcome::TerminalError,
            probability: 1.0,
        }]);
        for outcome in [Outcome::TerminalError, Outcome::Cancelled, Outcome::Timeout] {
            assert!(matches!(
                retry_pmf(body.clone(), 2, 0, &[outcome], None, Limits::default()),
                Err(AnalysisError::Unsupported(_))
            ));
        }
    }
    #[test]
    fn work_budget_accumulates_across_operations() {
        let p = pmf(vec![Mass {
            duration_ms: 1,
            outcome: Outcome::Success,
            probability: 1.0,
        }]);
        let limits = Limits {
            max_work: 2,
            ..Limits::default()
        };
        let _scope =
            ENDPOINT_WORK.with(|counter| WorkScope(counter.replace(Some((0, limits.max_work)))));
        p.compose(
            &p,
            Completion::Sequential,
            Some(Dependence::Independent),
            limits,
        )
        .unwrap();
        p.compose(
            &p,
            Completion::Sequential,
            Some(Dependence::Independent),
            limits,
        )
        .unwrap();
        assert_eq!(
            p.compose(
                &p,
                Completion::Sequential,
                Some(Dependence::Independent),
                limits
            ),
            Err(AnalysisError::WorkLimit)
        );
    }

    #[test]
    fn unrestricted_twenty_call_fanout_matches_frechet_example() {
        use tailcheck_ir::{Node, Operation};
        let mut nodes = BTreeMap::new();
        let mut dependencies = BTreeMap::new();
        let mut children = Vec::new();
        for index in 0..20 {
            let suffix = format!("{index}");
            let node_id = NodeId::new(format!("call_{suffix}")).unwrap();
            let contract_id = tailcheck_ir::DependencyId::new(format!("dep_{suffix}")).unwrap();
            nodes.insert(
                node_id.clone(),
                Node {
                    id: node_id.clone(),
                    source: None,
                    operation: Operation::Call {
                        contract: contract_id.clone(),
                    },
                },
            );
            dependencies.insert(
                contract_id.clone(),
                synthetic_contract(
                    contract_id.as_str(),
                    vec![(1, 0.995, Outcome::Success), (11, 0.005, Outcome::Success)],
                ),
            );
            children.push(node_id);
        }
        let root = NodeId::new("fanout").unwrap();
        nodes.insert(
            root.clone(),
            Node {
                id: root.clone(),
                source: None,
                operation: Operation::ParallelAll { children },
            },
        );

        let bounds =
            evaluate_manual_unrestricted(root, nodes, dependencies, Limits::default()).unwrap();
        assert!(bounds.deadline_miss.lower <= 0.005);
        assert!(bounds.deadline_miss.upper >= 0.10);
        assert!((bounds.deadline_miss.lower - 0.005).abs() < 1e-12);
        assert!((bounds.deadline_miss.upper - 0.10).abs() < 1e-12);
    }

    #[test]
    fn unrestricted_joint_lp_tightens_small_sequential_sum_bounds() {
        use tailcheck_ir::{Node, Operation};
        let first = NodeId::new("first").unwrap();
        let second = NodeId::new("second").unwrap();
        let first_contract = tailcheck_ir::DependencyId::new("first_dep").unwrap();
        let second_contract = tailcheck_ir::DependencyId::new("second_dep").unwrap();
        let root = NodeId::new("sequence").unwrap();
        let nodes = BTreeMap::from([
            (
                first.clone(),
                Node {
                    id: first.clone(),
                    source: None,
                    operation: Operation::Call {
                        contract: first_contract.clone(),
                    },
                },
            ),
            (
                second.clone(),
                Node {
                    id: second.clone(),
                    source: None,
                    operation: Operation::Call {
                        contract: second_contract.clone(),
                    },
                },
            ),
            (
                root.clone(),
                Node {
                    id: root.clone(),
                    source: None,
                    operation: Operation::Sequential {
                        children: vec![first, second],
                    },
                },
            ),
        ]);
        let outcomes = vec![(1, 0.6, Outcome::Success), (6, 0.4, Outcome::Success)];
        let dependencies = BTreeMap::from([
            (
                first_contract,
                synthetic_contract("first_dep", outcomes.clone()),
            ),
            (second_contract, synthetic_contract("second_dep", outcomes)),
        ]);
        let bounds =
            evaluate_manual_unrestricted(root, nodes, dependencies, Limits::default()).unwrap();
        assert!(bounds.deadline_miss.lower <= 0.0);
        assert!(bounds.deadline_miss.upper >= 0.4);
        assert!(bounds.deadline_miss.upper < 0.41);
        assert!(bounds.latency_miss.upper < 0.41);
    }

    #[test]
    fn unrestricted_joint_lp_matches_independent_two_event_frechet_oracle() {
        // For two Bernoulli events with marginals p and q, the exact feasible
        // intersection is [max(0,p+q-1), min(p,q)] and union is
        // [max(p,q), min(1,p+q)]. These formulas are independent of the LP.
        let probabilities = [0.0, 0.25, 0.5, 0.75, 1.0];
        for p in probabilities {
            for q in probabilities {
                let bernoulli = |low_ms, high_ms, probability| {
                    Pmf::new(vec![
                        Mass {
                            duration_ms: low_ms,
                            outcome: Outcome::Success,
                            probability: 1.0 - probability,
                        },
                        Mass {
                            duration_ms: high_ms,
                            outcome: Outcome::Success,
                            probability,
                        },
                    ])
                    .unwrap()
                };
                let pmfs = [bernoulli(1, 6, p), bernoulli(2, 7, q)];
                let intersection = joint_event_bounds(
                    &pmfs,
                    |state| state.iter().all(|mass| mass.duration_ms > 5),
                    Limits::default(),
                )
                .unwrap();
                let intersection_exact = (p + q - 1.0).max(0.0);
                let intersection_upper = p.min(q);
                assert!(intersection.lower <= intersection_exact + 1e-12);
                assert!(intersection.lower >= intersection_exact - 1e-12);
                assert!(intersection.upper >= intersection_upper - 1e-12);
                assert!(intersection.upper <= intersection_upper + 1e-12);

                let union = joint_event_bounds(
                    &pmfs,
                    |state| state.iter().any(|mass| mass.duration_ms > 5),
                    Limits::default(),
                )
                .unwrap();
                let union_lower = p.max(q);
                let union_exact_upper = (p + q).min(1.0);
                assert!(union.lower <= union_lower + 1e-12);
                assert!(union.lower >= union_lower - 1e-12);
                assert!(union.upper >= union_exact_upper - 1e-12);
                assert!(union.upper <= union_exact_upper + 1e-12);
            }
        }
    }

    #[test]
    fn unrestricted_sequence_sum_uses_wide_integer_accumulation() {
        let first = pmf(vec![Mass {
            duration_ms: u64::MAX,
            outcome: Outcome::Success,
            probability: 1.0,
        }]);
        let second = pmf(vec![Mass {
            duration_ms: 1,
            outcome: Outcome::Success,
            probability: 1.0,
        }]);
        let bounds = joint_event_bounds(
            &[first, second],
            |state| {
                state
                    .iter()
                    .map(|mass| u128::from(mass.duration_ms))
                    .sum::<u128>()
                    > u128::from(u64::MAX)
            },
            Limits::default(),
        )
        .unwrap();
        assert!(bounds.lower > 1.0 - 1e-12);
        assert_eq!(bounds.upper, 1.0);
    }

    #[test]
    fn resource_group_shared_slowdown_is_mixed_within_group() {
        use tailcheck_contracts::SlowdownState;
        use tailcheck_ir::{Node, Operation};
        let first = NodeId::new("group_call_a").unwrap();
        let second = NodeId::new("group_call_b").unwrap();
        let first_contract = tailcheck_ir::DependencyId::new("group_dep_a").unwrap();
        let second_contract = tailcheck_ir::DependencyId::new("group_dep_b").unwrap();
        let root = NodeId::new("group_fanout").unwrap();
        let nodes = BTreeMap::from([
            (
                first.clone(),
                Node {
                    id: first.clone(),
                    source: None,
                    operation: Operation::Call {
                        contract: first_contract.clone(),
                    },
                },
            ),
            (
                second.clone(),
                Node {
                    id: second.clone(),
                    source: None,
                    operation: Operation::Call {
                        contract: second_contract.clone(),
                    },
                },
            ),
            (
                root.clone(),
                Node {
                    id: root.clone(),
                    source: None,
                    operation: Operation::ParallelAll {
                        children: vec![first, second],
                    },
                },
            ),
        ]);
        let states = vec![
            SlowdownState {
                id: "normal".into(),
                probability_min: 0.98,
                probability_max: 0.98,
            },
            SlowdownState {
                id: "slowdown".into(),
                probability_min: 0.02,
                probability_max: 0.02,
            },
        ];
        let conditional_outcomes = BTreeMap::from([
            (
                "normal".into(),
                vec![tailcheck_contracts::OutcomePoint(1, 1.0, Outcome::Success)],
            ),
            (
                "slowdown".into(),
                vec![tailcheck_contracts::OutcomePoint(20, 1.0, Outcome::Success)],
            ),
        ]);
        let mut contract_a = synthetic_contract(
            "group_dep_a",
            vec![(1, 0.98, Outcome::Success), (20, 0.02, Outcome::Success)],
        );
        contract_a.slowdown_states = Some(states.clone());
        contract_a.conditional_independence = true;
        contract_a.conditional_outcomes = conditional_outcomes.clone();
        let mut contract_b = synthetic_contract(
            "group_dep_b",
            vec![(1, 0.98, Outcome::Success), (20, 0.02, Outcome::Success)],
        );
        contract_b.slowdown_states = Some(states);
        contract_b.conditional_independence = true;
        contract_b.conditional_outcomes = conditional_outcomes;
        let endpoint_id = EndpointId::new("group_endpoint").unwrap();
        let workload = tailcheck_ir::WorkloadId::new("unrestricted_workload").unwrap();
        let contracts = ContractSet {
            workloads: BTreeMap::new(),
            resource_groups: BTreeMap::new(),
            dependencies: BTreeMap::from([
                (first_contract, contract_a),
                (second_contract, contract_b),
            ]),
            endpoints: BTreeMap::new(),
        };
        let graph = ExecutionGraph {
            roots: BTreeMap::from([(endpoint_id.clone(), root)]),
            nodes,
            conditions: BTreeMap::new(),
            edges: vec![],
            dependency_uses: vec![],
        };
        let bounds = evaluate_resource_group_parallel_calls(
            &endpoint_id,
            &EndpointSlo {
                workload,
                deadline_ms: 10,
                max_miss_probability: 0.05,
            },
            &graph,
            &contracts,
            Limits::default(),
        )
        .unwrap();
        assert!(bounds.deadline_miss.lower <= 0.02);
        assert!(bounds.deadline_miss.upper >= 0.02);
        assert!(bounds.deadline_miss.upper < 0.021);
    }

    #[test]
    fn unrestricted_sequential_headline_is_definitely_over_budget() {
        use tailcheck_ir::{Node, Operation};
        let product = synthetic_contract(
            "product",
            vec![(4, 0.995, Outcome::Success), (11, 0.005, Outcome::Success)],
        );
        let risk = synthetic_contract(
            "risk",
            vec![(3, 0.98, Outcome::Success), (11, 0.02, Outcome::Success)],
        );
        let product_call = NodeId::new("product_call").unwrap();
        let risk_call = NodeId::new("risk_call").unwrap();
        let root = NodeId::new("checkout").unwrap();
        let bounds = evaluate_manual_unrestricted(
            root.clone(),
            BTreeMap::from([
                (
                    root.clone(),
                    Node {
                        id: root,
                        source: None,
                        operation: Operation::Sequential {
                            children: vec![product_call.clone(), risk_call.clone()],
                        },
                    },
                ),
                (
                    product_call.clone(),
                    Node {
                        id: product_call,
                        source: None,
                        operation: Operation::Call {
                            contract: product.id.clone(),
                        },
                    },
                ),
                (
                    risk_call.clone(),
                    Node {
                        id: risk_call,
                        source: None,
                        operation: Operation::Call {
                            contract: risk.id.clone(),
                        },
                    },
                ),
            ]),
            BTreeMap::from([(product.id.clone(), product), (risk.id.clone(), risk)]),
            Limits::default(),
        )
        .unwrap();
        assert!(bounds.deadline_miss.lower > 0.01);
        assert!(bounds.deadline_miss.lower <= 0.02);
        assert!(bounds.deadline_miss.upper >= 0.025);
        assert!((bounds.deadline_miss.upper - 0.025).abs() < 1e-12);
    }

    #[test]
    fn unrestricted_sequence_does_not_count_skipped_slow_call_as_latency_lower_bound() {
        use tailcheck_ir::{Node, Operation};
        let first = synthetic_contract("first", vec![(1, 1.0, Outcome::TerminalError)]);
        let second = synthetic_contract("second", vec![(11, 1.0, Outcome::Success)]);
        let first_call = NodeId::new("first_call").unwrap();
        let second_call = NodeId::new("second_call").unwrap();
        let root = NodeId::new("sequence_with_early_error").unwrap();
        let bounds = evaluate_manual_unrestricted(
            root.clone(),
            BTreeMap::from([
                (
                    root.clone(),
                    Node {
                        id: root,
                        source: None,
                        operation: Operation::Sequential {
                            children: vec![first_call.clone(), second_call.clone()],
                        },
                    },
                ),
                (
                    first_call.clone(),
                    Node {
                        id: first_call,
                        source: None,
                        operation: Operation::Call {
                            contract: first.id.clone(),
                        },
                    },
                ),
                (
                    second_call.clone(),
                    Node {
                        id: second_call,
                        source: None,
                        operation: Operation::Call {
                            contract: second.id.clone(),
                        },
                    },
                ),
            ]),
            BTreeMap::from([(first.id.clone(), first), (second.id.clone(), second)]),
            Limits::default(),
        )
        .unwrap();
        assert!(bounds.deadline_miss.lower > 0.999_999_999);
        assert_eq!(bounds.deadline_miss.upper, 1.0);
        assert!(bounds.unsuccessful.lower > 0.999_999_999);
        assert_eq!(bounds.unsuccessful.upper, 1.0);
        assert_eq!(bounds.latency_miss.lower, 0.0);
        assert!(bounds.latency_miss.upper < 1e-12);
    }

    #[test]
    fn unrestricted_nested_sum_is_explicitly_unsupported() {
        use tailcheck_ir::{Node, Operation};
        let root = NodeId::new("sequence").unwrap();
        let nested = NodeId::new("nested_sequence").unwrap();
        let call = NodeId::new("call").unwrap();
        let contract = synthetic_contract(
            "dep",
            vec![(1, 0.995, Outcome::Success), (11, 0.005, Outcome::Success)],
        );
        let result = evaluate_manual_unrestricted(
            root.clone(),
            BTreeMap::from([
                (
                    root.clone(),
                    Node {
                        id: root,
                        source: None,
                        operation: Operation::Sequential {
                            children: vec![nested.clone()],
                        },
                    },
                ),
                (
                    nested.clone(),
                    Node {
                        id: nested,
                        source: None,
                        operation: Operation::Sequential {
                            children: vec![call.clone()],
                        },
                    },
                ),
                (
                    call.clone(),
                    Node {
                        id: call,
                        source: None,
                        operation: Operation::Call {
                            contract: contract.id.clone(),
                        },
                    },
                ),
            ]),
            BTreeMap::from([(contract.id.clone(), contract)]),
            Limits::default(),
        );
        assert!(matches!(result, Err(AnalysisError::Unsupported(_))));
    }

    #[test]
    fn frechet_union_bounds_contain_exhaustive_small_joint_distributions() {
        // Enumerate every non-empty support over three Bernoulli event bits,
        // assigning equal mass to each supported atom.
        for support in 1u16..(1u16 << 8) {
            let atom_count = support.count_ones() as f64;
            let mut marginals = [0u32; 3];
            let mut union_count = 0u32;
            for atom in 0u8..8 {
                if support & (1u16 << atom) == 0 {
                    continue;
                }
                for (event, count) in marginals.iter_mut().enumerate() {
                    if atom & (1 << event) != 0 {
                        *count += 1;
                    }
                }
                if atom != 0 {
                    union_count += 1;
                }
            }
            let events = marginals.map(|count| {
                let p = f64::from(count) / atom_count;
                ProbabilityBounds { lower: p, upper: p }
            });
            let bounds = frechet_union_bounds(&events).unwrap();
            let actual_union = f64::from(union_count) / atom_count;
            assert!(bounds.lower <= actual_union, "support mask {support}");
            assert!(actual_union <= bounds.upper, "support mask {support}");
        }
    }

    #[test]
    fn support_and_intermediate_limits_accept_exact_budget_and_reject_overflow() {
        let left = pmf(vec![
            Mass {
                duration_ms: 1,
                outcome: Outcome::Success,
                probability: 0.5,
            },
            Mass {
                duration_ms: 2,
                outcome: Outcome::Success,
                probability: 0.5,
            },
        ]);
        let right = pmf(vec![Mass {
            duration_ms: 3,
            outcome: Outcome::Success,
            probability: 1.0,
        }]);
        let exact_limit = Limits {
            max_support: 2,
            max_intermediate: 2,
            max_operations: 10,
            max_work: 2,
            max_joint_states: 100,
        };
        assert!(
            left.compose(
                &right,
                Completion::Sequential,
                Some(Dependence::Independent),
                exact_limit,
            )
            .is_ok()
        );
        for limits in [
            Limits {
                max_support: 1,
                ..exact_limit
            },
            Limits {
                max_intermediate: 1,
                ..exact_limit
            },
        ] {
            assert!(matches!(
                left.compose(
                    &right,
                    Completion::Sequential,
                    Some(Dependence::Independent),
                    limits,
                ),
                Err(AnalysisError::SupportLimit {
                    needed: 2,
                    limit: 1
                })
            ));
        }
        assert_eq!(
            left.compose(
                &right,
                Completion::Sequential,
                Some(Dependence::Independent),
                Limits {
                    max_work: 1,
                    ..exact_limit
                },
            ),
            Err(AnalysisError::WorkLimit)
        );
    }

    #[test]
    fn repeat_and_retry_stop_at_the_cumulative_work_budget() {
        let success = pmf(vec![Mass {
            duration_ms: 1,
            outcome: Outcome::Success,
            probability: 1.0,
        }]);
        let retryable = pmf(vec![Mass {
            duration_ms: 1,
            outcome: Outcome::RetryableError,
            probability: 1.0,
        }]);
        let within_budget = Limits {
            max_work: 2,
            ..Limits::default()
        };
        {
            let _scope = WorkScope(ENDPOINT_WORK.with(|counter| counter.replace(Some((0, 2)))));
            assert!(repeat_pmf(success.clone(), 2, RepeatMode::Serial, within_budget).is_ok());
        }
        {
            let _scope = WorkScope(ENDPOINT_WORK.with(|counter| counter.replace(Some((0, 1)))));
            assert_eq!(
                repeat_pmf(
                    success,
                    2,
                    RepeatMode::Serial,
                    Limits {
                        max_work: 1,
                        ..Limits::default()
                    }
                ),
                Err(AnalysisError::WorkLimit)
            );
        }
        {
            let _scope = WorkScope(ENDPOINT_WORK.with(|counter| counter.replace(Some((0, 2)))));
            assert!(
                retry_pmf(
                    retryable.clone(),
                    2,
                    0,
                    &[Outcome::RetryableError],
                    None,
                    within_budget,
                )
                .is_ok()
            );
        }
        {
            let _scope = WorkScope(ENDPOINT_WORK.with(|counter| counter.replace(Some((0, 1)))));
            assert_eq!(
                retry_pmf(
                    retryable,
                    2,
                    0,
                    &[Outcome::RetryableError],
                    None,
                    Limits {
                        max_work: 1,
                        ..Limits::default()
                    },
                ),
                Err(AnalysisError::WorkLimit)
            );
        }
    }

    #[test]
    fn operation_limit_and_manual_graph_failures_are_explicit() {
        let root = NodeId::new("root").unwrap();
        let unknown = tailcheck_ir::Node {
            id: root.clone(),
            source: None,
            operation: Operation::Unknown {
                reason: "test-only unsupported operation".into(),
            },
        };
        assert!(matches!(
            evaluate_manual_graph(
                root.clone(),
                BTreeMap::from([(root.clone(), unknown.clone())]),
                Limits {
                    max_operations: 2,
                    ..Limits::default()
                }
            ),
            Err(AnalysisError::Unsupported(_))
        ));
        assert_eq!(
            evaluate_manual_graph(
                root.clone(),
                BTreeMap::from([(root.clone(), unknown)]),
                Limits {
                    max_operations: 1,
                    ..Limits::default()
                }
            ),
            Err(AnalysisError::WorkLimit)
        );

        let missing = NodeId::new("missing_child").unwrap();
        let incomplete = tailcheck_ir::Node {
            id: root.clone(),
            source: None,
            operation: Operation::Sequential {
                children: vec![missing],
            },
        };
        assert!(matches!(
            evaluate_manual_graph(
                root.clone(),
                BTreeMap::from([(root, incomplete)]),
                Limits::default()
            ),
            Err(AnalysisError::MissingReference(_))
        ));
    }

    #[test]
    fn recursive_manual_graph_stops_at_the_depth_guard() {
        let make_chain = |depth: usize| {
            let mut nodes = BTreeMap::new();
            for index in 0..depth {
                let id = NodeId::new(format!("node{index}")).unwrap();
                let child = NodeId::new(format!("node{}", index + 1)).unwrap();
                nodes.insert(
                    id.clone(),
                    tailcheck_ir::Node {
                        id,
                        source: None,
                        operation: Operation::Sequential {
                            children: vec![child],
                        },
                    },
                );
            }
            let leaf = NodeId::new(format!("node{depth}")).unwrap();
            nodes.insert(
                leaf.clone(),
                tailcheck_ir::Node {
                    id: leaf.clone(),
                    source: None,
                    operation: Operation::Unknown {
                        reason: "depth probe".into(),
                    },
                },
            );
            (NodeId::new("node0").unwrap(), nodes)
        };
        let (root, at_limit) = make_chain(128);
        assert!(matches!(
            evaluate_manual_graph(root, at_limit, Limits::default()),
            Err(AnalysisError::Unsupported(_))
        ));
        let (root, over_limit) = make_chain(129);
        assert_eq!(
            evaluate_manual_graph(root, over_limit, Limits::default()),
            Err(AnalysisError::WorkLimit)
        );
    }
    #[test]
    fn sequential_sum_and_parallel_max_preserve_outcomes() {
        let a = pmf(vec![
            Mass {
                duration_ms: 4,
                outcome: Outcome::Success,
                probability: 0.5,
            },
            Mass {
                duration_ms: 8,
                outcome: Outcome::RetryableError,
                probability: 0.5,
            },
        ]);
        let b = pmf(vec![Mass {
            duration_ms: 3,
            outcome: Outcome::Success,
            probability: 1.0,
        }]);
        let seq = a
            .compose(
                &b,
                Completion::Sequential,
                Some(Dependence::Independent),
                Limits::default(),
            )
            .unwrap();
        assert!(
            seq.masses
                .iter()
                .any(|m| m.duration_ms == 7 && m.outcome == Outcome::Success)
        );
        // A sequential flow stops after an unsuccessful child; later children do not run.
        assert!(
            seq.masses
                .iter()
                .any(|m| m.duration_ms == 8 && m.outcome == Outcome::RetryableError)
        );
        let skipped = pmf(vec![Mass {
            duration_ms: 100,
            outcome: Outcome::Success,
            probability: 1.0,
        }]);
        let after_failure = seq
            .compose(
                &skipped,
                Completion::Sequential,
                Some(Dependence::Independent),
                Limits::default(),
            )
            .unwrap();
        assert!(
            after_failure
                .masses
                .iter()
                .any(|m| { m.duration_ms == 8 && m.outcome == Outcome::RetryableError })
        );
        assert!(!after_failure.masses.iter().any(|m| m.duration_ms == 108));
        let par = a
            .compose(
                &b,
                Completion::ParallelAll,
                Some(Dependence::Independent),
                Limits::default(),
            )
            .unwrap();
        assert!(par.masses.iter().any(|m| m.duration_ms == 4));
    }
    #[test]
    fn refuses_implicit_independence() {
        let p = pmf(vec![Mass {
            duration_ms: 1,
            outcome: Outcome::Success,
            probability: 1.0,
        }]);
        assert_eq!(
            p.compose(&p, Completion::Sequential, None, Limits::default()),
            Err(AnalysisError::MissingIndependenceAssertion)
        );
    }
    #[test]
    fn mass_and_support_are_checked() {
        assert!(matches!(
            Pmf::new(vec![Mass {
                duration_ms: 1,
                outcome: Outcome::Success,
                probability: 0.8
            }]),
            Err(AnalysisError::InvalidMass(_))
        ));
        let p = pmf(vec![Mass {
            duration_ms: 1,
            outcome: Outcome::Success,
            probability: 1.0,
        }]);
        assert!(matches!(
            p.compose(
                &p,
                Completion::Sequential,
                Some(Dependence::Independent),
                Limits {
                    max_support: 0,
                    max_intermediate: 10,
                    max_operations: 10,
                    max_work: 4,
                    max_joint_states: 100,
                }
            ),
            Err(AnalysisError::SupportLimit { .. })
        ));
    }
    #[test]
    fn input_mass_validation_matches_contract_validation() {
        for probabilities in [
            vec![0.1, 0.2, 0.7],
            vec![0.0, 0.4, 0.6],
            vec![0.4, 0.599_999_999_5],
        ] {
            let masses = probabilities
                .iter()
                .enumerate()
                .map(|(index, probability)| Mass {
                    duration_ms: index as u64,
                    outcome: Outcome::Success,
                    probability: *probability,
                })
                .collect();
            assert_eq!(
                Pmf::new(masses).is_ok(),
                tailcheck_contracts::has_normalized_probability_mass(probabilities.iter().copied())
            );
        }
    }
    #[test]
    fn zero_mass_is_omitted_but_positive_small_mass_and_aggregation_are_preserved() {
        let distribution = Pmf::new(vec![
            Mass {
                duration_ms: 1,
                outcome: Outcome::Success,
                probability: 0.0,
            },
            Mass {
                duration_ms: 2,
                outcome: Outcome::Success,
                probability: 0.2,
            },
            Mass {
                duration_ms: 2,
                outcome: Outcome::Success,
                probability: 0.3,
            },
            Mass {
                duration_ms: 3,
                outcome: Outcome::TerminalError,
                probability: 0.5,
            },
        ])
        .unwrap();
        assert_eq!(distribution.masses.len(), 2);
        assert!(distribution.masses.iter().all(|mass| mass.duration_ms != 1));
        assert!(distribution.masses.iter().any(|mass| {
            mass.duration_ms == 2
                && mass.outcome == Outcome::Success
                && (mass.probability - 0.5).abs() < 1e-12
        }));

        let small = Pmf::new(vec![
            Mass {
                duration_ms: 4,
                outcome: Outcome::Success,
                probability: 1e-200,
            },
            Mass {
                duration_ms: 5,
                outcome: Outcome::Success,
                probability: 0.5,
            },
            Mass {
                duration_ms: 6,
                outcome: Outcome::TerminalError,
                probability: 0.5,
            },
        ])
        .unwrap();
        assert!(
            small
                .masses
                .iter()
                .any(|mass| mass.duration_ms == 4 && mass.probability > 0.0)
        );
    }
    #[test]
    fn deadline_boundary_is_not_a_miss() {
        let p = pmf(vec![Mass {
            duration_ms: 5,
            outcome: Outcome::Success,
            probability: 1.0,
        }]);
        assert!(p.deadline_miss(5).upper < 1e-12);
    }
    #[test]
    fn count_distribution_is_mixed_across_each_count() {
        let child = pmf(vec![Mass {
            duration_ms: 10,
            outcome: Outcome::Success,
            probability: 1.0,
        }]);
        let once = repeat_pmf(child.clone(), 1, RepeatMode::Serial, Limits::default()).unwrap();
        let twice = repeat_pmf(child, 2, RepeatMode::Serial, Limits::default()).unwrap();
        let mixed = mix_pmfs(vec![(0.25, once), (0.75, twice)], Limits::default()).unwrap();
        assert!(
            mixed
                .masses
                .iter()
                .any(|m| m.duration_ms == 10 && (m.probability - 0.25).abs() < 1e-12)
        );
        assert!(
            mixed
                .masses
                .iter()
                .any(|m| m.duration_ms == 20 && (m.probability - 0.75).abs() < 1e-12)
        );
    }
    #[test]
    fn retry_stops_on_success_and_retries_only_selected_outcomes() {
        let body = pmf(vec![
            Mass {
                duration_ms: 2,
                outcome: Outcome::Success,
                probability: 0.5,
            },
            Mass {
                duration_ms: 3,
                outcome: Outcome::RetryableError,
                probability: 0.5,
            },
        ]);
        let retried = retry_pmf(
            body,
            2,
            1,
            &[Outcome::RetryableError],
            None,
            Limits::default(),
        )
        .unwrap();
        let fast_success = retried
            .masses
            .iter()
            .find(|m| m.duration_ms == 2 && m.outcome == Outcome::Success)
            .unwrap();
        assert!((fast_success.probability - 0.5).abs() < 1e-12);
        let second_attempt = retried
            .masses
            .iter()
            .find(|m| m.duration_ms == 6 && m.outcome == Outcome::Success)
            .unwrap();
        assert!((second_attempt.probability - 0.25).abs() < 1e-12);
        let terminal = pmf(vec![Mass {
            duration_ms: 3,
            outcome: Outcome::TerminalError,
            probability: 1.0,
        }]);
        assert_eq!(
            retry_pmf(
                terminal,
                4,
                2,
                &[Outcome::RetryableError],
                None,
                Limits::default()
            )
            .unwrap()
            .masses[0]
                .duration_ms,
            3
        );
    }
    #[test]
    fn hedge_selects_first_success_waits_after_failure_and_respects_work_limit() {
        let a = pmf(vec![Mass {
            duration_ms: 5,
            outcome: Outcome::Success,
            probability: 1.0,
        }]);
        let b = pmf(vec![Mass {
            duration_ms: 2,
            outcome: Outcome::Success,
            probability: 1.0,
        }]);
        let result = hedge_pmf(&a, &b, 4, CancelPolicy::Cancel, Limits::default()).unwrap();
        assert_eq!(result.masses[0].duration_ms, 5);
        assert!(hedge_pmf(&a, &b, 4, CancelPolicy::Continue, Limits::default()).is_err());
    }
    #[test]
    fn hedge_does_not_return_on_first_failure() {
        let primary = pmf(vec![Mass {
            duration_ms: 2,
            outcome: Outcome::RetryableError,
            probability: 1.0,
        }]);
        let backup = pmf(vec![Mass {
            duration_ms: 3,
            outcome: Outcome::TerminalError,
            probability: 1.0,
        }]);
        let result = hedge_pmf(
            &primary,
            &backup,
            4,
            CancelPolicy::Cancel,
            Limits::default(),
        )
        .unwrap();
        assert_eq!(result.masses[0].duration_ms, 7);
        assert_eq!(result.masses[0].outcome, Outcome::TerminalError);
    }
    #[test]
    fn probability_bound_components_are_separate() {
        let p = pmf(vec![
            Mass {
                duration_ms: 9,
                outcome: Outcome::Success,
                probability: 0.4,
            },
            Mass {
                duration_ms: 2,
                outcome: Outcome::RetryableError,
                probability: 0.6,
            },
        ]);
        assert!(p.latency_miss(5).lower <= 0.4 && p.latency_miss(5).upper >= 0.4);
        assert!(p.unsuccessful().lower <= 0.6 && p.unsuccessful().upper >= 0.6);
    }
    #[test]
    fn deterministic_small_parallel_cases_are_sound() {
        for t1 in 0..4u64 {
            for t2 in 0..4u64 {
                let left = pmf(vec![Mass {
                    duration_ms: t1,
                    outcome: Outcome::Success,
                    probability: 1.0,
                }]);
                let right = pmf(vec![Mass {
                    duration_ms: t2,
                    outcome: Outcome::Success,
                    probability: 1.0,
                }]);
                let composed = left
                    .compose(
                        &right,
                        Completion::ParallelAll,
                        Some(Dependence::Independent),
                        Limits::default(),
                    )
                    .unwrap();
                let exact = if t1.max(t2) > 2 { 1.0 } else { 0.0 };
                let bounds = composed.deadline_miss(2);
                assert!(bounds.lower <= exact && exact <= bounds.upper);
            }
        }
    }
    #[test]
    fn validates_non_finite_and_zero_probability_support() {
        assert!(matches!(
            Pmf::new(vec![Mass {
                duration_ms: 1,
                outcome: Outcome::Success,
                probability: f64::NAN
            }]),
            Err(AnalysisError::InvalidProbability)
        ));
        let zero = pmf(vec![
            Mass {
                duration_ms: 1,
                outcome: Outcome::Success,
                probability: 0.0,
            },
            Mass {
                duration_ms: 2,
                outcome: Outcome::Success,
                probability: 1.0,
            },
        ]);
        assert_eq!(zero.masses.len(), 1);
    }
    #[test]
    fn fixed_repeat_counts_and_zero_unit_mixture_weights() {
        let child = pmf(vec![Mass {
            duration_ms: 3,
            outcome: Outcome::Success,
            probability: 1.0,
        }]);
        assert_eq!(
            repeat_pmf(child.clone(), 0, RepeatMode::Serial, Limits::default())
                .unwrap()
                .masses[0]
                .duration_ms,
            0
        );
        assert_eq!(
            repeat_pmf(child.clone(), 2, RepeatMode::Serial, Limits::default())
                .unwrap()
                .masses[0]
                .duration_ms,
            6
        );
        let mixed = mix_pmfs(
            vec![
                (
                    0.0,
                    pmf(vec![Mass {
                        duration_ms: 99,
                        outcome: Outcome::Success,
                        probability: 1.0,
                    }]),
                ),
                (1.0, child),
            ],
            Limits::default(),
        )
        .unwrap();
        assert!(
            mixed
                .masses
                .iter()
                .all(|m| m.duration_ms == 3 && (m.probability - 1.0).abs() < 1e-12)
        );
        assert!(matches!(
            mix_pmfs(
                vec![(
                    0.8,
                    pmf(vec![Mass {
                        duration_ms: 1,
                        outcome: Outcome::Success,
                        probability: 1.0
                    }])
                )],
                Limits::default()
            ),
            Err(AnalysisError::InvalidMass(_))
        ));
    }
    #[test]
    fn timeout_boundary_and_all_outcome_classes_are_preserved() {
        let p = pmf(vec![
            Mass {
                duration_ms: 5,
                outcome: Outcome::Success,
                probability: 0.2,
            },
            Mass {
                duration_ms: 6,
                outcome: Outcome::Success,
                probability: 0.2,
            },
            Mass {
                duration_ms: 3,
                outcome: Outcome::RetryableError,
                probability: 0.2,
            },
            Mass {
                duration_ms: 3,
                outcome: Outcome::TerminalError,
                probability: 0.2,
            },
            Mass {
                duration_ms: 3,
                outcome: Outcome::Cancelled,
                probability: 0.2,
            },
        ]);
        let timed = Pmf::new(
            p.masses
                .into_iter()
                .map(|m| {
                    if m.duration_ms > 5 {
                        Mass {
                            duration_ms: 5,
                            outcome: Outcome::Timeout,
                            probability: m.probability,
                        }
                    } else {
                        m
                    }
                })
                .collect(),
        )
        .unwrap();
        assert!(
            timed
                .masses
                .iter()
                .any(|m| m.duration_ms == 5 && m.outcome == Outcome::Success)
        );
        assert!(
            timed
                .masses
                .iter()
                .any(|m| m.duration_ms == 5 && m.outcome == Outcome::Timeout)
        );
        for outcome in [
            Outcome::RetryableError,
            Outcome::TerminalError,
            Outcome::Cancelled,
        ] {
            assert!(timed.masses.iter().any(|m| m.outcome == outcome));
        }
    }
    #[test]
    fn retry_exhaustion_returns_final_attempt_and_cancel_is_not_retried() {
        let cancelled = pmf(vec![Mass {
            duration_ms: 4,
            outcome: Outcome::Cancelled,
            probability: 1.0,
        }]);
        let result = retry_pmf(
            cancelled,
            3,
            2,
            &[Outcome::RetryableError],
            None,
            Limits::default(),
        )
        .unwrap();
        assert_eq!(result.masses[0].duration_ms, 4);
        assert_eq!(result.masses[0].outcome, Outcome::Cancelled);
        let exhausted = pmf(vec![Mass {
            duration_ms: 2,
            outcome: Outcome::RetryableError,
            probability: 1.0,
        }]);
        let result = retry_pmf(
            exhausted,
            2,
            1,
            &[Outcome::RetryableError],
            None,
            Limits::default(),
        )
        .unwrap();
        assert_eq!(result.masses[0].duration_ms, 5);
        assert_eq!(result.masses[0].outcome, Outcome::RetryableError);
    }
    #[test]
    fn endpoint_refuses_multiple_branch_factors_without_joint_model() {
        use std::collections::BTreeMap;
        use tailcheck_ir::WorkloadId;
        let ids = ["root", "inner", "left", "right", "other"].map(|v| NodeId::new(v).unwrap());
        let root = ids[0].clone();
        let inner = ids[1].clone();
        let yes = ids[2].clone();
        let no = ids[3].clone();
        let other = ids[4].clone();
        let nodes = BTreeMap::from([
            (
                root.clone(),
                tailcheck_ir::Node {
                    id: root.clone(),
                    source: None,
                    operation: Operation::Branch {
                        condition: "region".into(),
                        yes: inner.clone(),
                        no: other.clone(),
                    },
                },
            ),
            (
                inner.clone(),
                tailcheck_ir::Node {
                    id: inner.clone(),
                    source: None,
                    operation: Operation::Branch {
                        condition: "plan".into(),
                        yes: yes.clone(),
                        no: no.clone(),
                    },
                },
            ),
            (
                yes.clone(),
                tailcheck_ir::Node {
                    id: yes.clone(),
                    source: None,
                    operation: Operation::Unknown {
                        reason: "leaf".into(),
                    },
                },
            ),
            (
                no.clone(),
                tailcheck_ir::Node {
                    id: no.clone(),
                    source: None,
                    operation: Operation::Unknown {
                        reason: "leaf".into(),
                    },
                },
            ),
            (
                other.clone(),
                tailcheck_ir::Node {
                    id: other.clone(),
                    source: None,
                    operation: Operation::Unknown {
                        reason: "leaf".into(),
                    },
                },
            ),
        ]);
        let endpoint_id = EndpointId::new("ep").unwrap();
        let workload = WorkloadId::new("w").unwrap();
        let graph = ExecutionGraph {
            roots: BTreeMap::from([(endpoint_id.clone(), root)]),
            nodes,
            conditions: BTreeMap::from([("region".into(), 0.5), ("plan".into(), 0.5)]),
            edges: vec![],
            dependency_uses: vec![],
        };
        let contracts = ContractSet {
            workloads: BTreeMap::new(),
            resource_groups: BTreeMap::new(),
            dependencies: BTreeMap::new(),
            endpoints: BTreeMap::new(),
        };
        let slo = EndpointSlo {
            workload,
            deadline_ms: 10,
            max_miss_probability: 0.1,
        };
        assert!(matches!(
            evaluate_endpoint(
                &endpoint_id,
                &slo,
                &graph,
                &contracts,
                Some(Dependence::Independent),
                Limits::default()
            ),
            Err(AnalysisError::Unsupported(_))
        ));
    }
    #[test]
    fn retry_deadline_includes_backoff_and_final_attempt() {
        let body = pmf(vec![Mass {
            duration_ms: 4,
            outcome: Outcome::RetryableError,
            probability: 1.0,
        }]);
        let result = retry_pmf(
            body,
            2,
            2,
            &[Outcome::RetryableError],
            Some(5),
            Limits::default(),
        )
        .unwrap();
        assert_eq!(result.masses[0].duration_ms, 5);
        assert_eq!(result.masses[0].outcome, Outcome::Timeout);
    }
    #[test]
    fn deterministic_pmf_invariants_hold_over_grid() {
        for p in [0.0, 0.25, 0.5, 0.75, 1.0] {
            for t1 in 0..4u64 {
                for t2 in 0..4u64 {
                    let distribution = pmf(vec![
                        Mass {
                            duration_ms: t1,
                            outcome: Outcome::Success,
                            probability: p,
                        },
                        Mass {
                            duration_ms: t2,
                            outcome: Outcome::TerminalError,
                            probability: 1.0 - p,
                        },
                    ]);
                    let total: f64 = distribution.masses.iter().map(|m| m.probability).sum();
                    assert!((total - 1.0).abs() < 1e-12);
                    let mut previous = 0.0;
                    for deadline in 0..5u64 {
                        let current: f64 = distribution
                            .masses
                            .iter()
                            .filter(|m| m.duration_ms <= deadline)
                            .map(|m| m.probability)
                            .sum();
                        assert!(current >= previous);
                        previous = current;
                    }
                }
            }
        }
    }
    #[test]
    fn single_branch_preserves_declared_arm_weights() {
        use std::collections::BTreeMap;
        use tailcheck_ir::{DependencyId, ResourceGroupId, WorkloadId};
        let ep = EndpointId::new("branch_ep").unwrap();
        let workload = WorkloadId::new("w").unwrap();
        let fast = DependencyId::new("fast").unwrap();
        let slow = DependencyId::new("slow").unwrap();
        let group = ResourceGroupId::new("g").unwrap();
        let contract = |id: DependencyId, duration: u64| tailcheck_contracts::DependencyContract {
            id,
            workload: workload.clone(),
            load_rps: 1.0,
            load_range: tailcheck_contracts::LoadRange {
                min_rps: 0.0,
                max_rps: 2.0,
            },
            load_assumptions: None,
            resource_group: group.clone(),
            additional_resource_groups: Vec::new(),
            additional_slowdown_states: BTreeMap::new(),
            slowdown_states: None,
            conditional_independence: false,
            conditional_outcomes: BTreeMap::new(),
            provenance: tailcheck_contracts::Provenance::Synthetic {
                source: "fixture".into(),
            },
            measurement: tailcheck_contracts::MeasurementMetadata {
                window: "fixture".into(),
                sample_count: 0,
                observed_load: tailcheck_contracts::LoadRange {
                    min_rps: 0.0,
                    max_rps: 2.0,
                },
                expires_at: None,
            },
            outcomes: vec![tailcheck_contracts::OutcomePoint(
                duration,
                1.0,
                Outcome::Success,
            )],
        };
        let root = NodeId::new("root").unwrap();
        let yes = NodeId::new("yes").unwrap();
        let no = NodeId::new("no").unwrap();
        let nodes = BTreeMap::from([
            (
                root.clone(),
                tailcheck_ir::Node {
                    id: root.clone(),
                    source: None,
                    operation: Operation::Branch {
                        condition: "region".into(),
                        yes: yes.clone(),
                        no: no.clone(),
                    },
                },
            ),
            (
                yes.clone(),
                tailcheck_ir::Node {
                    id: yes.clone(),
                    source: None,
                    operation: Operation::Call {
                        contract: fast.clone(),
                    },
                },
            ),
            (
                no.clone(),
                tailcheck_ir::Node {
                    id: no.clone(),
                    source: None,
                    operation: Operation::Call {
                        contract: slow.clone(),
                    },
                },
            ),
        ]);
        let graph = ExecutionGraph {
            roots: BTreeMap::from([(ep.clone(), root)]),
            nodes,
            conditions: BTreeMap::from([("region".into(), 0.25)]),
            edges: vec![],
            dependency_uses: vec![],
        };
        let contracts = ContractSet {
            workloads: BTreeMap::new(),
            resource_groups: BTreeMap::new(),
            dependencies: BTreeMap::from([
                (fast.clone(), contract(fast, 2)),
                (slow.clone(), contract(slow, 8)),
            ]),
            endpoints: BTreeMap::new(),
        };
        let slo = EndpointSlo {
            workload,
            deadline_ms: 5,
            max_miss_probability: 0.5,
        };
        let (pmf, bounds) = evaluate_endpoint(
            &ep,
            &slo,
            &graph,
            &contracts,
            Some(Dependence::Independent),
            Limits::default(),
        )
        .unwrap();
        assert_eq!(pmf.masses.len(), 2);
        assert!(
            pmf.masses
                .iter()
                .any(|m| m.duration_ms == 2 && (m.probability - 0.25).abs() < 1e-12)
        );
        assert!(
            pmf.masses
                .iter()
                .any(|m| m.duration_ms == 8 && (m.probability - 0.75).abs() < 1e-12)
        );
        assert!(bounds.lower <= 0.75 && bounds.upper >= 0.75);
    }
    #[test]
    fn shared_condition_is_decided_once_across_ordered_occurrences() {
        use std::collections::BTreeMap;
        use tailcheck_ir::{DependencyId, ResourceGroupId, WorkloadId};
        let endpoint_id = EndpointId::new("shared").unwrap();
        let workload = WorkloadId::new("w").unwrap();
        let group = ResourceGroupId::new("g").unwrap();
        let fast = DependencyId::new("fast").unwrap();
        let fail = DependencyId::new("fail").unwrap();
        let make_contract = |id, duration, outcome| tailcheck_contracts::DependencyContract {
            id,
            workload: workload.clone(),
            load_rps: 1.0,
            load_range: tailcheck_contracts::LoadRange {
                min_rps: 0.0,
                max_rps: 2.0,
            },
            load_assumptions: None,
            resource_group: group.clone(),
            additional_resource_groups: Vec::new(),
            additional_slowdown_states: BTreeMap::new(),
            slowdown_states: None,
            conditional_independence: false,
            conditional_outcomes: BTreeMap::new(),
            provenance: tailcheck_contracts::Provenance::Synthetic {
                source: "test".into(),
            },
            measurement: tailcheck_contracts::MeasurementMetadata {
                window: "test".into(),
                sample_count: 0,
                observed_load: tailcheck_contracts::LoadRange {
                    min_rps: 0.0,
                    max_rps: 2.0,
                },
                expires_at: None,
            },
            outcomes: vec![tailcheck_contracts::OutcomePoint(duration, 1.0, outcome)],
        };
        let ids = [
            "root", "branch.0", "branch.1", "call.0.y", "call.0.n", "call.1.y", "call.1.n",
        ]
        .map(|id| NodeId::new(id).unwrap());
        let root = ids[0].clone();
        let branch0 = ids[1].clone();
        let branch1 = ids[2].clone();
        let call0y = ids[3].clone();
        let call0n = ids[4].clone();
        let call1y = ids[5].clone();
        let call1n = ids[6].clone();
        let node = |id: NodeId, operation| tailcheck_ir::Node {
            id,
            source: None,
            operation,
        };
        let nodes = BTreeMap::from([
            (
                root.clone(),
                node(
                    root.clone(),
                    Operation::Sequential {
                        children: vec![branch0.clone(), branch1.clone()],
                    },
                ),
            ),
            (
                branch0.clone(),
                node(
                    branch0.clone(),
                    Operation::Branch {
                        condition: "region".into(),
                        yes: call0y.clone(),
                        no: call0n.clone(),
                    },
                ),
            ),
            (
                branch1.clone(),
                node(
                    branch1.clone(),
                    Operation::Branch {
                        condition: "region".into(),
                        yes: call1y.clone(),
                        no: call1n.clone(),
                    },
                ),
            ),
            (
                call0y.clone(),
                node(
                    call0y,
                    Operation::Call {
                        contract: fast.clone(),
                    },
                ),
            ),
            (
                call0n.clone(),
                node(
                    call0n,
                    Operation::Call {
                        contract: fail.clone(),
                    },
                ),
            ),
            (
                call1y.clone(),
                node(
                    call1y,
                    Operation::Call {
                        contract: fast.clone(),
                    },
                ),
            ),
            (
                call1n.clone(),
                node(
                    call1n,
                    Operation::Call {
                        contract: fail.clone(),
                    },
                ),
            ),
        ]);
        let graph = ExecutionGraph {
            roots: BTreeMap::from([(endpoint_id.clone(), root)]),
            nodes,
            conditions: BTreeMap::from([("region".into(), 0.25)]),
            edges: vec![],
            dependency_uses: vec![],
        };
        let contracts = ContractSet {
            workloads: BTreeMap::new(),
            resource_groups: BTreeMap::new(),
            dependencies: BTreeMap::from([
                (fast.clone(), make_contract(fast, 2, Outcome::Success)),
                (fail.clone(), make_contract(fail, 5, Outcome::TerminalError)),
            ]),
            endpoints: BTreeMap::new(),
        };
        let slo = EndpointSlo {
            workload,
            deadline_ms: 10,
            max_miss_probability: 0.5,
        };
        let (result, _) = evaluate_endpoint(
            &endpoint_id,
            &slo,
            &graph,
            &contracts,
            Some(Dependence::Independent),
            Limits::default(),
        )
        .unwrap();
        assert_eq!(result.masses.len(), 2);
        assert!(result.masses.iter().any(|m| {
            m.duration_ms == 4
                && m.outcome == Outcome::Success
                && (m.probability - 0.25).abs() < 1e-12
        }));
        assert!(result.masses.iter().any(|m| {
            m.duration_ms == 5
                && m.outcome == Outcome::TerminalError
                && (m.probability - 0.75).abs() < 1e-12
        }));
        assert!(!result.masses.iter().any(|m| m.duration_ms == 7));
        let fast = ExactDistribution::from([((2, Outcome::Success), 1.0)]);
        let failure = ExactDistribution::from([((5, Outcome::TerminalError), 1.0)]);
        let expected = oracle_mix(&[
            (0.25, oracle_compose(&fast, &fast, Completion::Sequential)),
            (0.75, failure),
        ]);
        assert_oracle_encloses(&result, &expected);
    }
    #[test]
    fn independent_enumeration_is_an_oracle_for_two_call_sequence() {
        let left = pmf(vec![
            Mass {
                duration_ms: 4,
                outcome: Outcome::Success,
                probability: 0.8,
            },
            Mass {
                duration_ms: 9,
                outcome: Outcome::Success,
                probability: 0.2,
            },
        ]);
        let right = pmf(vec![
            Mass {
                duration_ms: 3,
                outcome: Outcome::Success,
                probability: 0.5,
            },
            Mass {
                duration_ms: 8,
                outcome: Outcome::TerminalError,
                probability: 0.5,
            },
        ]);
        let analyzed = left
            .compose(
                &right,
                Completion::Sequential,
                Some(Dependence::Independent),
                Limits::default(),
            )
            .unwrap();
        let exact = oracle_compose(
            &oracle_atoms(&left.masses),
            &oracle_atoms(&right.masses),
            Completion::Sequential,
        );
        assert_oracle_encloses(&analyzed, &exact);
        let exact_miss = exact
            .iter()
            .filter(|((duration, outcome), _)| *duration > 10 || *outcome != Outcome::Success)
            .map(|(_, probability)| probability)
            .sum::<f64>();
        let bound = analyzed.deadline_miss(10);
        assert!(bound.lower <= exact_miss && exact_miss <= bound.upper);
    }

    #[test]
    fn independent_oracle_covers_parallel_outcome_precedence() {
        let left = pmf(vec![
            Mass {
                duration_ms: 2,
                outcome: Outcome::RetryableError,
                probability: 0.4,
            },
            Mass {
                duration_ms: 3,
                outcome: Outcome::TerminalError,
                probability: 0.6,
            },
        ]);
        let right = pmf(vec![
            Mass {
                duration_ms: 4,
                outcome: Outcome::Timeout,
                probability: 0.25,
            },
            Mass {
                duration_ms: 5,
                outcome: Outcome::Cancelled,
                probability: 0.75,
            },
        ]);
        let analyzed = left
            .compose(
                &right,
                Completion::ParallelAll,
                Some(Dependence::Independent),
                Limits::default(),
            )
            .unwrap();
        let expected = oracle_compose(
            &oracle_atoms(&left.masses),
            &oracle_atoms(&right.masses),
            Completion::ParallelAll,
        );
        assert_oracle_encloses(&analyzed, &expected);
    }

    #[test]
    fn independent_oracle_covers_mixtures_and_finite_repeats() {
        let fast = pmf(vec![
            Mass {
                duration_ms: 2,
                outcome: Outcome::Success,
                probability: 0.75,
            },
            Mass {
                duration_ms: 3,
                outcome: Outcome::RetryableError,
                probability: 0.25,
            },
        ]);
        let slow = pmf(vec![Mass {
            duration_ms: 5,
            outcome: Outcome::Success,
            probability: 1.0,
        }]);
        let fast_exact = oracle_atoms(&fast.masses);
        let slow_exact = oracle_atoms(&slow.masses);
        let mixture = mix_pmfs(
            vec![(0.4, fast.clone()), (0.6, slow.clone())],
            Limits::default(),
        )
        .unwrap();
        assert_oracle_encloses(
            &mixture,
            &oracle_mix(&[(0.4, fast_exact.clone()), (0.6, slow_exact.clone())]),
        );
        let serial = repeat_pmf(fast.clone(), 3, RepeatMode::Serial, Limits::default()).unwrap();
        assert_oracle_encloses(
            &serial,
            &oracle_repeat(&fast_exact, 3, Completion::Sequential),
        );
        let parallel = repeat_pmf(fast, 2, RepeatMode::ParallelAll, Limits::default()).unwrap();
        assert_oracle_encloses(
            &parallel,
            &oracle_repeat(&fast_exact, 2, Completion::ParallelAll),
        );
    }

    #[test]
    fn independent_oracle_covers_retry_backoff_and_deadline() {
        let body = pmf(vec![
            Mass {
                duration_ms: 2,
                outcome: Outcome::RetryableError,
                probability: 0.4,
            },
            Mass {
                duration_ms: 3,
                outcome: Outcome::Success,
                probability: 0.6,
            },
        ]);
        for (attempts, backoff, deadline) in [(3, 1, None), (3, 2, Some(7)), (1, 0, None)] {
            let analyzed = retry_pmf(
                body.clone(),
                attempts,
                backoff,
                &[Outcome::RetryableError],
                deadline,
                Limits::default(),
            )
            .unwrap();
            let expected = oracle_retry(&oracle_atoms(&body.masses), attempts, backoff, deadline);
            assert_oracle_encloses(&analyzed, &expected);
        }
    }

    #[test]
    fn independent_oracle_covers_timeout_and_hedge() {
        use tailcheck_ir::{DependencyId, ResourceGroupId, WorkloadId};
        let endpoint = EndpointId::new("timeout_ep").unwrap();
        let dependency = DependencyId::new("timeout_dep").unwrap();
        let workload = WorkloadId::new("timeout_workload").unwrap();
        let group = ResourceGroupId::new("timeout_group").unwrap();
        let call = NodeId::new("timeout_call").unwrap();
        let root = NodeId::new("timeout_root").unwrap();
        let graph = ExecutionGraph {
            roots: BTreeMap::from([(endpoint.clone(), root.clone())]),
            nodes: BTreeMap::from([
                (
                    root.clone(),
                    tailcheck_ir::Node {
                        id: root.clone(),
                        source: None,
                        operation: Operation::Timeout {
                            deadline_ms: 5,
                            body: call.clone(),
                            cancel: CancelPolicy::Cancel,
                        },
                    },
                ),
                (
                    call.clone(),
                    tailcheck_ir::Node {
                        id: call.clone(),
                        source: None,
                        operation: Operation::Call {
                            contract: dependency.clone(),
                        },
                    },
                ),
            ]),
            conditions: BTreeMap::new(),
            edges: vec![tailcheck_ir::GraphEdge {
                from: root.clone(),
                to: call.clone(),
                kind: tailcheck_ir::EdgeKind::Timeout,
                ordinal: 0,
            }],
            dependency_uses: vec![],
        };
        let contract = tailcheck_contracts::DependencyContract {
            id: dependency.clone(),
            workload: workload.clone(),
            load_rps: 1.0,
            load_range: tailcheck_contracts::LoadRange {
                min_rps: 0.0,
                max_rps: 2.0,
            },
            load_assumptions: None,
            resource_group: group.clone(),
            additional_resource_groups: Vec::new(),
            additional_slowdown_states: BTreeMap::new(),
            slowdown_states: None,
            conditional_independence: false,
            conditional_outcomes: BTreeMap::new(),
            provenance: tailcheck_contracts::Provenance::Synthetic {
                source: "oracle-fixture".into(),
            },
            measurement: tailcheck_contracts::MeasurementMetadata {
                window: "fixture".into(),
                sample_count: 0,
                observed_load: tailcheck_contracts::LoadRange {
                    min_rps: 0.0,
                    max_rps: 2.0,
                },
                expires_at: None,
            },
            outcomes: vec![
                tailcheck_contracts::OutcomePoint(3, 0.4, Outcome::Success),
                tailcheck_contracts::OutcomePoint(8, 0.6, Outcome::TerminalError),
            ],
        };
        let contracts = ContractSet {
            workloads: BTreeMap::new(),
            resource_groups: BTreeMap::new(),
            dependencies: BTreeMap::from([(dependency, contract)]),
            endpoints: BTreeMap::new(),
        };
        let (timed, _) = evaluate_endpoint(
            &endpoint,
            &EndpointSlo {
                workload,
                deadline_ms: 5,
                max_miss_probability: 1.0,
            },
            &graph,
            &contracts,
            Some(Dependence::Independent),
            Limits::default(),
        )
        .unwrap();
        let body_exact = ExactDistribution::from([
            ((3, Outcome::Success), 0.4),
            ((8, Outcome::TerminalError), 0.6),
        ]);
        let expected = oracle_timeout(&body_exact, 5);
        assert_oracle_encloses(&timed, &expected);

        let body = pmf(vec![
            Mass {
                duration_ms: 3,
                outcome: Outcome::Success,
                probability: 0.4,
            },
            Mass {
                duration_ms: 8,
                outcome: Outcome::TerminalError,
                probability: 0.6,
            },
        ]);
        let backup = pmf(vec![
            Mass {
                duration_ms: 2,
                outcome: Outcome::Success,
                probability: 0.5,
            },
            Mass {
                duration_ms: 4,
                outcome: Outcome::RetryableError,
                probability: 0.5,
            },
        ]);
        let hedged = hedge_pmf(&body, &backup, 2, CancelPolicy::Cancel, Limits::default()).unwrap();
        let expected = oracle_hedge(&body_exact, &oracle_atoms(&backup.masses), 2);
        assert_oracle_encloses(&hedged, &expected);
        assert!(hedge_pmf(&body, &backup, 2, CancelPolicy::Continue, Limits::default()).is_err());
    }
}
