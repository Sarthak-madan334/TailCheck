use crate::git::{ChangedFile, GitError, Repository};
use crate::{DependenceTier, Format};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Write,
    path::PathBuf,
};
use tailcheck_analysis::{
    Dependence, EndpointBounds, Limits, ProbabilityBounds, evaluate_endpoint,
    evaluate_resource_group_parallel_calls, evaluate_unrestricted_direct_calls,
};
use tailcheck_dsl::{ValidatedProject, parse_str};
use tailcheck_ir::{EndpointId, ExecutionGraph, Operation};

#[derive(Serialize)]
struct DiffReport {
    schema_version: u32,
    valid: bool,
    analysis_performed: bool,
    base: String,
    head: String,
    dependence_tier: &'static str,
    changed_files: Vec<ChangedFile>,
    semantic_changes: Vec<SemanticChange>,
    endpoints: Vec<EndpointDiff>,
    exit_code: u8,
}
#[derive(Serialize)]
struct SemanticChange {
    endpoint: String,
    change: &'static str,
    details: Vec<&'static str>,
    affected_dependencies: Vec<String>,
    operation_paths: Vec<String>,
    operation_paths_truncated: bool,
}
#[derive(Serialize)]
struct EndpointDiff {
    endpoint: String,
    classification: &'static str,
    base: Option<[f64; 2]>,
    head: Option<[f64; 2]>,
    change: Option<[f64; 2]>,
    budget: Option<f64>,
    diagnostics: Vec<String>,
}

pub struct DiffOptions {
    pub repo: PathBuf,
    pub base: String,
    pub head: String,
    pub merge_base: bool,
    pub config: PathBuf,
    pub base_config: Option<PathBuf>,
    pub head_config: Option<PathBuf>,
    pub tier: DependenceTier,
    pub limits: Limits,
}

fn tier_name(tier: DependenceTier) -> &'static str {
    match tier {
        DependenceTier::Independent => "independent",
        DependenceTier::ResourceGroup => "resource_group",
        DependenceTier::Unrestricted => "unrestricted",
    }
}

pub fn run(options: DiffOptions, format: Format, out: &mut impl Write) -> u8 {
    let result = build_report(options);
    let report = match result {
        Ok(report) => report,
        Err(error) => {
            let code = match &error {
                GitError::InvalidRevision(_) | GitError::ShallowHistory(_) => 2,
                GitError::TimedOut | GitError::OutputLimit => 4,
                _ => 3,
            };
            match format {
                Format::Json => {
                    let _ = serde_json::to_writer(
                        &mut *out,
                        &serde_json::json!({"schema_version":1,"valid":false,"analysis_performed":false,"exit_code":code,"diagnostics":[{"code":"TCDIFF","message":error.to_string()}]}),
                    );
                    let _ = writeln!(out);
                }
                Format::Text => {
                    let _ = writeln!(out, "DIFF ERROR ({code}): {error}");
                }
            }
            return code;
        }
    };
    let code = report.exit_code;
    match format {
        Format::Json => {
            let _ = serde_json::to_writer(&mut *out, &report);
            let _ = writeln!(out);
        }
        Format::Text => {
            let _ = writeln!(
                out,
                "{}..{} ({})",
                report.base, report.head, report.dependence_tier
            );
            for e in &report.endpoints {
                let _ = writeln!(
                    out,
                    "{} {} {:?} -> {:?} delta {:?}",
                    e.endpoint, e.classification, e.base, e.head, e.change
                );
            }
            for f in &report.changed_files {
                let _ = writeln!(out, "{} {}", f.status, f.path);
            }
        }
    }
    code
}

fn build_report(options: DiffOptions) -> Result<DiffReport, GitError> {
    let repo = Repository::discover(&options.repo)?;
    let base_config = crate::git::validate_relative_path(
        options.base_config.as_deref().unwrap_or(&options.config),
    )?;
    let head_config = crate::git::validate_relative_path(
        options.head_config.as_deref().unwrap_or(&options.config),
    )?;
    let selected_base = repo.resolve_revision(&options.base)?;
    let head_hash = repo.resolve_revision(&options.head)?;
    let base_hash = if options.merge_base {
        repo.merge_base(&selected_base, &head_hash)?
    } else {
        selected_base
    };
    let base_project = load_project(&repo, &base_hash, &base_config)?;
    let head_project = load_project(&repo, &head_hash, &head_config)?;
    let changed_files = repo.changed_files(&base_hash, &head_hash)?;
    let semantic_changes = semantic_changes(&base_project, &head_project);
    let mut statuses = Vec::new();
    let endpoints = compare_endpoints(
        &base_project,
        &head_project,
        options.tier,
        options.limits,
        &mut statuses,
    );
    let exit_code = crate::aggregate_exit_codes(&statuses);
    Ok(DiffReport {
        schema_version: 1,
        valid: true,
        analysis_performed: true,
        base: base_hash,
        head: head_hash,
        dependence_tier: tier_name(options.tier),
        changed_files,
        semantic_changes,
        endpoints,
        exit_code,
    })
}

fn load_project(repo: &Repository, hash: &str, config: &str) -> Result<ValidatedProject, GitError> {
    let bytes = repo.read_blob(hash, std::path::Path::new(config), 1_048_576)?;
    let text = std::str::from_utf8(&bytes)
        .map_err(|_| GitError::InvalidPath("configuration is not UTF-8".into()))?;
    parse_str(text)
        .map_err(|_| GitError::CommandFailed(format!("configuration at {hash} is invalid")))
}

fn semantic_changes(base: &ValidatedProject, head: &ValidatedProject) -> Vec<SemanticChange> {
    let ids = base
        .contracts
        .endpoints
        .keys()
        .chain(head.contracts.endpoints.keys())
        .cloned()
        .collect::<BTreeSet<_>>();
    let mut changes = Vec::new();
    for id in ids {
        let before = endpoint_fingerprint(&id, &base.graph, &base.contracts);
        let after = endpoint_fingerprint(&id, &head.graph, &head.contracts);
        if before == after {
            continue;
        }
        let (change, details) = match (
            base.contracts.endpoints.get(&id),
            head.contracts.endpoints.get(&id),
        ) {
            (None, Some(_)) => ("added", vec!["endpoint_added"]),
            (Some(_), None) => ("removed", vec!["endpoint_removed"]),
            (Some(old), Some(new)) => {
                let mut d = Vec::new();
                if old != new {
                    d.push("slo_or_workload_changed");
                }
                if endpoint_fingerprint(&id, &base.graph, &base.contracts)
                    != endpoint_fingerprint(&id, &head.graph, &head.contracts)
                {
                    d.push("execution_or_dependency_contract_changed");
                }
                ("modified", d)
            }
            _ => unreachable!(),
        };
        let affected_dependencies = crate::endpoint_dependency_ids(&id, &base.graph)
            .into_iter()
            .chain(crate::endpoint_dependency_ids(&id, &head.graph))
            .map(|dependency| dependency.to_string())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let before_paths = operation_map(&id, &base.graph);
        let after_paths = operation_map(&id, &head.graph);
        let mut operation_paths = before_paths
            .keys()
            .chain(after_paths.keys())
            .filter(|path| before_paths.get(*path) != after_paths.get(*path))
            .cloned()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();
        let operation_paths_truncated = operation_paths.len() > 256;
        operation_paths.truncate(256);
        changes.push(SemanticChange {
            endpoint: id.to_string(),
            change,
            details,
            affected_dependencies,
            operation_paths,
            operation_paths_truncated,
        });
    }
    changes
}

fn endpoint_fingerprint(
    id: &EndpointId,
    graph: &ExecutionGraph,
    contracts: &tailcheck_contracts::ContractSet,
) -> String {
    let mut parts = Vec::new();
    if let Some(slo) = contracts.endpoints.get(id) {
        parts.push(serde_json::to_string(slo).unwrap_or_default());
    }
    let mut seen = BTreeSet::new();
    let mut todo = graph
        .roots
        .get(id)
        .cloned()
        .map(|root| vec![("root".to_owned(), root)])
        .unwrap_or_default();
    while let Some((path, node_id)) = todo.pop() {
        if !seen.insert(node_id.clone()) {
            continue;
        }
        if let Some(node) = graph.nodes.get(&node_id) {
            let mut op = serde_json::to_value(&node.operation).unwrap_or_default();
            if let Some(map) = op.as_object_mut() {
                for key in ["children", "body", "yes", "no", "arms", "primary", "backup"] {
                    map.remove(key);
                }
            }
            parts.push(format!("{path}:{}", op));
            if let Operation::Call { contract } = &node.operation {
                if let Some(value) = contracts.dependencies.get(contract) {
                    parts.push(serde_json::to_string(value).unwrap_or_default());
                }
            }
            for (n, child) in node.operation.child_ids().into_iter().enumerate().rev() {
                todo.push((format!("{path}/{n}"), child.clone()));
            }
        }
    }
    parts.sort();
    parts.join("\n")
}

fn operation_map(id: &EndpointId, graph: &ExecutionGraph) -> BTreeMap<String, String> {
    let mut result = BTreeMap::new();
    let mut seen = BTreeSet::new();
    let mut todo = graph
        .roots
        .get(id)
        .cloned()
        .map(|root| vec![("root".to_owned(), root)])
        .unwrap_or_default();
    while let Some((path, node_id)) = todo.pop() {
        if !seen.insert(node_id.clone()) {
            continue;
        }
        if let Some(node) = graph.nodes.get(&node_id) {
            let mut operation = serde_json::to_value(&node.operation).unwrap_or_default();
            if let Some(object) = operation.as_object_mut() {
                for key in ["children", "body", "yes", "no", "arms", "primary", "backup"] {
                    object.remove(key);
                }
            }
            result.insert(path.clone(), operation.to_string());
            for (index, child) in node.operation.child_ids().into_iter().enumerate().rev() {
                todo.push((format!("{path}/{index}"), child.clone()));
            }
        }
    }
    result
}

fn analyze(
    project: &ValidatedProject,
    id: &EndpointId,
    tier: DependenceTier,
    limits: Limits,
) -> Result<ProbabilityBounds, String> {
    let slo = project
        .contracts
        .endpoints
        .get(id)
        .ok_or_else(|| "endpoint has no SLO".to_owned())?;
    let full = ProbabilityBounds {
        lower: 0.0,
        upper: 1.0,
    };
    if project
        .contracts
        .workloads
        .get(&slo.workload)
        .is_some_and(|workload| workload.profile.is_some())
    {
        return Ok(full);
    }
    if crate::endpoint_dependency_ids(id, &project.graph)
        .iter()
        .filter_map(|dependency| project.contracts.dependencies.get(dependency))
        .any(|contract| {
            matches!(
                contract.provenance,
                tailcheck_contracts::Provenance::Empirical { .. }
                    | tailcheck_contracts::Provenance::Measured { .. }
            )
        })
    {
        return Ok(full);
    }
    let result = match tier {
        DependenceTier::Independent => evaluate_endpoint(
            id,
            slo,
            &project.graph,
            &project.contracts,
            Some(Dependence::Independent),
            limits,
        )
        .map(|(pmf, bounds)| {
            (
                bounds,
                pmf.latency_miss(slo.deadline_ms),
                pmf.unsuccessful(),
            )
        }),
        DependenceTier::ResourceGroup => evaluate_resource_group_parallel_calls(
            id,
            slo,
            &project.graph,
            &project.contracts,
            limits,
        )
        .map(|b: EndpointBounds| (b.deadline_miss, b.latency_miss, b.unsuccessful)),
        DependenceTier::Unrestricted => {
            evaluate_unrestricted_direct_calls(id, slo, &project.graph, &project.contracts, limits)
                .map(|b: EndpointBounds| (b.deadline_miss, b.latency_miss, b.unsuccessful))
        }
    }
    .map_err(|e| format!("{e:?}"))?;
    if project
        .graph
        .nodes
        .values()
        .any(|n| matches!(n.operation, Operation::Unknown { .. }))
    {
        return Err("unknown operation prevents certification".into());
    }
    Ok(result.0)
}

fn compare_endpoints(
    base: &ValidatedProject,
    head: &ValidatedProject,
    tier: DependenceTier,
    limits: Limits,
    statuses: &mut Vec<u8>,
) -> Vec<EndpointDiff> {
    let ids = base
        .contracts
        .endpoints
        .keys()
        .chain(head.contracts.endpoints.keys())
        .cloned()
        .collect::<BTreeSet<_>>();
    ids.into_iter()
        .map(|id| {
            let b = base.contracts.endpoints.get(&id);
            let h = head.contracts.endpoints.get(&id);
            let budget = h.or(b).map(|s| s.max_miss_probability);
            let (before, after, classification, change, diagnostics, status) = match (b, h) {
                (None, Some(slo)) => match analyze(head, &id, tier, limits) {
                    Ok(bounds) => {
                        let failed = bounds.lower > slo.max_miss_probability;
                        let inconclusive = bounds.upper > slo.max_miss_probability;
                        let mut diagnostics =
                            vec!["No base evidence exists for this endpoint".into()];
                        diagnostics.extend(uncertainty_diagnostics(head, &id));
                        (
                            None,
                            Some([bounds.lower, bounds.upper]),
                            if failed {
                                "ADDED_ENDPOINT_FAIL"
                            } else if inconclusive {
                                "ADDED_ENDPOINT_INCONCLUSIVE"
                            } else {
                                "ADDED_ENDPOINT"
                            },
                            None,
                            diagnostics,
                            if failed {
                                1
                            } else if inconclusive {
                                2
                            } else {
                                0
                            },
                        )
                    }
                    Err(reason) => {
                        let unsupported = reason.contains("Unsupported");
                        (
                            None,
                            None,
                            if unsupported {
                                "UNSUPPORTED"
                            } else {
                                "INCONCLUSIVE"
                            },
                            None,
                            vec![reason],
                            if unsupported { 4 } else { 2 },
                        )
                    }
                },
                (Some(_), None) => (
                    None,
                    None,
                    "REMOVED_ENDPOINT",
                    None,
                    vec!["Endpoint was removed".into()],
                    0,
                ),
                (Some(old), Some(new)) => {
                    let old_bounds = analyze(base, &id, tier, limits);
                    let new_bounds = analyze(head, &id, tier, limits);
                    let policy_changed =
                        assumption_fingerprint(&id, base) != assumption_fingerprint(&id, head);
                    match (old_bounds, new_bounds) {
                        (Ok(x), Ok(y)) => {
                            let delta = interval_delta(x, y);
                            let category = if policy_changed && y.lower > new.max_miss_probability {
                                "INCOMPATIBLE_POLICY_HEAD_FAIL"
                            } else if policy_changed {
                                "INCOMPATIBLE_POLICY"
                            } else if x.upper <= old.max_miss_probability
                                && y.lower > new.max_miss_probability
                            {
                                "NEW_FAILURE"
                            } else if x.lower > old.max_miss_probability
                                && y.lower > new.max_miss_probability
                            {
                                "EXISTING_FAILURE"
                            } else if y.lower > new.max_miss_probability {
                                "FAIL"
                            } else if delta[0] > 0.0 {
                                "CONFIRMED_REGRESSION"
                            } else if delta[1] > 0.0 {
                                "POSSIBLE_REGRESSION"
                            } else if delta[1] < 0.0 {
                                "IMPROVEMENT"
                            } else {
                                "NO_REGRESSION"
                            };
                            let status = if y.lower > new.max_miss_probability
                                || category == "FAIL"
                                || category == "NEW_FAILURE"
                                || category == "CONFIRMED_REGRESSION"
                                || category == "EXISTING_FAILURE"
                            {
                                1
                            } else if category == "POSSIBLE_REGRESSION"
                                || category == "INCOMPATIBLE_POLICY"
                            {
                                2
                            } else {
                                0
                            };
                            let mut diagnostics = Vec::new();
                            if policy_changed {
                                diagnostics
                                    .push(load_assumption_diagnostic(old, new, base, head, &id));
                            }
                            diagnostics.extend(uncertainty_diagnostics(base, &id));
                            diagnostics.extend(uncertainty_diagnostics(head, &id));
                            (
                                Some([x.lower, x.upper]),
                                Some([y.lower, y.upper]),
                                category,
                                Some(delta),
                                diagnostics,
                                status,
                            )
                        }
                        (x, y) => {
                            let unsupported = [&x, &y].into_iter().any(|result| {
                                result.as_ref().err().is_some_and(|reason| {
                                    reason.contains("Unsupported") || reason.contains("not modeled")
                                })
                            });
                            let why = [x.err(), y.err()]
                                .into_iter()
                                .flatten()
                                .collect::<Vec<_>>()
                                .join("; ");
                            (
                                None,
                                None,
                                if unsupported {
                                    "UNSUPPORTED"
                                } else {
                                    "INCONCLUSIVE"
                                },
                                None,
                                vec![why],
                                if unsupported { 4 } else { 2 },
                            )
                        }
                    }
                }
                _ => unreachable!(),
            };
            statuses.push(status);
            EndpointDiff {
                endpoint: id.to_string(),
                classification,
                base: before,
                head: after,
                change,
                budget,
                diagnostics,
            }
        })
        .collect()
}

fn interval_delta(base: ProbabilityBounds, head: ProbabilityBounds) -> [f64; 2] {
    if base == head {
        return [0.0, 0.0];
    }
    [
        next_down(head.lower - base.upper),
        next_up(head.upper - base.lower),
    ]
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

fn assumption_fingerprint(id: &EndpointId, project: &ValidatedProject) -> String {
    let mut values = Vec::new();
    if let Some(slo) = project.contracts.endpoints.get(id) {
        values.push(serde_json::to_string(slo).unwrap_or_default());
        if let Some(workload) = project.contracts.workloads.get(&slo.workload) {
            values.push(serde_json::to_string(workload).unwrap_or_default());
        }
    }
    let mut pending = project
        .graph
        .roots
        .get(id)
        .cloned()
        .into_iter()
        .collect::<Vec<_>>();
    let mut seen = BTreeSet::new();
    while let Some(node_id) = pending.pop() {
        if !seen.insert(node_id.clone()) {
            continue;
        }
        if let Some(node) = project.graph.nodes.get(&node_id) {
            if let Operation::Call { contract } = &node.operation {
                if let Some(contract) = project.contracts.dependencies.get(contract) {
                    let mut assumptions = contract.clone();
                    assumptions.outcomes.clear();
                    assumptions.conditional_outcomes.clear();
                    values.push(serde_json::to_string(&assumptions).unwrap_or_default());
                }
            }
            pending.extend(node.operation.child_ids().into_iter().cloned());
        }
    }
    values.sort();
    values.join("\n")
}

fn load_assumption_diagnostic(
    old: &tailcheck_contracts::EndpointSlo,
    new: &tailcheck_contracts::EndpointSlo,
    base: &ValidatedProject,
    head: &ValidatedProject,
    id: &EndpointId,
) -> String {
    let old_load = base
        .contracts
        .workloads
        .get(&old.workload)
        .map(|w| w.load_rps);
    let new_load = head
        .contracts
        .workloads
        .get(&new.workload)
        .map(|w| w.load_rps);
    if old_load != new_load || old.workload != new.workload {
        format!(
            "{id}: workload/load assumptions changed; base load={old_load:?} rps, head load={new_load:?} rps; risk intervals are not directly comparable"
        )
    } else {
        let dependencies = crate::endpoint_dependency_ids(id, &base.graph)
            .into_iter()
            .chain(crate::endpoint_dependency_ids(id, &head.graph))
            .collect::<BTreeSet<_>>();
        let load_changes = dependencies
            .into_iter()
            .filter_map(|dependency| {
                let old_contract = base.contracts.dependencies.get(&dependency);
                let new_contract = head.contracts.dependencies.get(&dependency);
                (old_contract != new_contract).then(|| {
                    format!(
                        "{} base={:?} rps [{:?}, {:?}], head={:?} rps [{:?}, {:?}]",
                        dependency,
                        old_contract.map(|c| c.load_rps),
                        old_contract.map(|c| c.load_range.min_rps),
                        old_contract.map(|c| c.load_range.max_rps),
                        new_contract.map(|c| c.load_rps),
                        new_contract.map(|c| c.load_range.min_rps),
                        new_contract.map(|c| c.load_range.max_rps)
                    )
                })
            })
            .take(32)
            .collect::<Vec<_>>();
        format!(
            "{id}: dependency load, deployment, provenance, or dependence assumptions changed; risk intervals are not directly comparable. {}",
            if load_changes.is_empty() {
                "No dependency load metadata changed.".to_owned()
            } else {
                format!("Dependency load evidence: {}", load_changes.join("; "))
            }
        )
    }
}

fn uncertainty_diagnostics(project: &ValidatedProject, id: &EndpointId) -> Vec<String> {
    let mut messages = Vec::new();
    if project
        .contracts
        .endpoints
        .get(id)
        .and_then(|slo| project.contracts.workloads.get(&slo.workload))
        .is_some_and(|workload| workload.profile.is_some())
    {
        messages.push(format!("{id}: request-mix workload profile is not represented in the graph; bounds widened to [0, 1]"));
    }
    if crate::endpoint_dependency_ids(id, &project.graph)
        .iter()
        .filter_map(|dependency| project.contracts.dependencies.get(dependency))
        .any(|contract| {
            matches!(
                contract.provenance,
                tailcheck_contracts::Provenance::Empirical { .. }
                    | tailcheck_contracts::Provenance::Measured { .. }
            )
        })
    {
        messages.push(format!(
            "{id}: empirical/measured samples lack confidence bounds; bounds widened to [0, 1]"
        ));
    }
    messages
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn change_interval_uses_outward_cross_subtraction() {
        let base = ProbabilityBounds {
            lower: 0.005,
            upper: 0.005,
        };
        let head = ProbabilityBounds {
            lower: 0.02,
            upper: 0.025,
        };
        let change = interval_delta(base, head);
        assert!(change[0] <= 0.015);
        assert!(change[1] >= 0.02);
    }

    #[test]
    fn identical_risk_bounds_have_no_spurious_regression_interval() {
        let risk = ProbabilityBounds {
            lower: 0.005,
            upper: 0.005,
        };
        assert_eq!(interval_delta(risk, risk), [0.0, 0.0]);
    }

    #[test]
    fn aggregate_exit_code_uses_documented_precedence() {
        assert_eq!(crate::aggregate_exit_codes(&[4, 2]), 4);
        assert_eq!(crate::aggregate_exit_codes(&[1, 4, 2]), 1);
        assert_eq!(crate::aggregate_exit_codes(&[3, 1]), 3);
        assert_eq!(crate::aggregate_exit_codes(&[]), 0);
    }

    #[test]
    fn revision_diff_reads_both_committed_configs_and_tracks_semantics() {
        use std::{
            fs,
            process::Command,
            sync::atomic::{AtomicU64, Ordering},
        };
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "tailcheck-diff-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            let output = Command::new("git")
                .current_dir(&dir)
                .args(args)
                .output()
                .unwrap();
            assert!(output.status.success(), "git {} failed", args.join(" "));
        };
        git(&["init", "--quiet"]);
        git(&["config", "user.name", "TailCheck Test"]);
        git(&["config", "user.email", "tailcheck@example.invalid"]);
        let fixture = include_str!("../../../examples/valid/checkout_regression.toml");
        fs::write(dir.join("model.toml"), fixture).unwrap();
        git(&["add", "--", "model.toml"]);
        git(&["commit", "--quiet", "-m", "base"]);
        let base = git_string(&dir, &["rev-parse", "HEAD"]);
        fs::write(
            dir.join("model.toml"),
            fixture.replacen("[40, 0.995, \"success\"]", "[45, 0.995, \"success\"]", 1),
        )
        .unwrap();
        git(&["add", "--", "model.toml"]);
        git(&["commit", "--quiet", "-m", "head"]);
        let head = git_string(&dir, &["rev-parse", "HEAD"]);
        let report = build_report(DiffOptions {
            repo: dir.clone(),
            base,
            head,
            merge_base: false,
            config: PathBuf::from("model.toml"),
            base_config: None,
            head_config: None,
            tier: DependenceTier::Unrestricted,
            limits: Limits::default(),
        })
        .unwrap();
        assert_eq!(report.changed_files.len(), 1);
        assert_eq!(report.semantic_changes.len(), 1);
        assert_eq!(report.semantic_changes[0].endpoint, "checkout");
        assert!(
            report.semantic_changes[0]
                .affected_dependencies
                .contains(&"product".to_owned())
        );
        let _ = fs::remove_dir_all(&dir);
    }

    fn git_string(root: &std::path::Path, args: &[&str]) -> String {
        let output = std::process::Command::new("git")
            .current_dir(root)
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success());
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }
}
