//! Load-scoped SLO, workload and dependency contract domain types.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tailcheck_ir::{DependencyId, Diagnostic, ResourceGroupId, WorkloadId};

/// Source class of a contract distribution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Provenance {
    Synthetic { source: String },
    Empirical { source: String },
}

/// Contracted distribution entry: duration in milliseconds, probability, outcome.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OutcomePoint(pub u64, pub f64, pub tailcheck_ir::Outcome);

/// Inclusive load interval in requests per second.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoadRange {
    pub min_rps: f64,
    pub max_rps: f64,
}

/// Workload rates and deployment identity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Workload {
    pub id: WorkloadId,
    pub load_rps: f64,
    pub background_rps: f64,
    pub deployment: String,
    pub traffic_class: String,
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
    pub resource_group: ResourceGroupId,
    pub provenance: Provenance,
    pub measurement: MeasurementMetadata,
    pub outcomes: Vec<OutcomePoint>,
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
pub fn validate_contracts(contracts: &ContractSet, tolerance: f64) -> Vec<Diagnostic> {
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
    }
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
        if matches!(&d.provenance, Provenance::Empirical { .. }) && d.measurement.sample_count == 0
        {
            out.push(diag(
                "TCC012",
                format!("{p}.measurement.sample_count"),
                "empirical contracts require a positive sample count".into(),
            ));
        }
        let source = match &d.provenance {
            Provenance::Synthetic { source } | Provenance::Empirical { source } => source,
        };
        if source.trim().is_empty() {
            out.push(diag(
                "TCC013",
                format!("{p}.provenance.source"),
                "provenance source is required".into(),
            ));
        }
        if !d.outcomes.is_empty() {
            let mut sum = 0.0;
            for (i, OutcomePoint(_ms, probability, _outcome)) in d.outcomes.iter().enumerate() {
                if !probability.is_finite() || !(0.0..=1.0).contains(probability) {
                    out.push(diag(
                        "TCC014",
                        format!("dependencies.{id}.outcomes[{i}].probability"),
                        "probability must be finite and non-negative".into(),
                    ));
                } else {
                    sum += *probability;
                }
            }
            if (sum - 1.0).abs() > tolerance {
                out.push(diag(
                    "TCC015",
                    format!("{p}.outcomes"),
                    format!("probabilities sum to {sum}; expected 1 within {tolerance}"),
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
                    resource_group: g,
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
        assert!(
            validate_contracts(&c, 1e-9)
                .iter()
                .any(|d| d.code == "TCC015")
        );
    }
}
