//! TailCheck M1 command implementation.
use clap::{Parser, Subcommand, ValueEnum};
use serde::Serialize;
use std::{
    collections::BTreeSet,
    fs,
    io::{self, Read, Write},
    path::PathBuf,
};
use tailcheck_analysis::{
    Dependence, EndpointBounds, Limits, evaluate_endpoint, evaluate_resource_group_parallel_calls,
    evaluate_unrestricted_direct_calls,
};
use tailcheck_contracts::{DependencyContract, Provenance};
use tailcheck_dsl::{ValidatedProject, parse_str};
use tailcheck_ir::{Diagnostic, ExecutionGraph, Operation};

mod diff;
mod git;
mod probe;

#[derive(Debug, Parser)]
#[command(
    name = "tailcheck",
    version,
    about = "Validate load-scoped performance contracts and execution models"
)]
pub struct Args {
    #[arg(long, global = true, value_enum, default_value = "text")]
    pub format: Format,
    #[command(subcommand)]
    pub command: Command,
}
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum Format {
    Text,
    Json,
}
#[derive(Debug, Clone, Copy, ValueEnum)]
pub enum DependenceTier {
    Independent,
    ResourceGroup,
    Unrestricted,
}
#[derive(Debug, Subcommand)]
pub enum Command {
    Init {
        #[arg(long, default_value = "tailcheck.toml")]
        path: PathBuf,
        #[arg(long)]
        force: bool,
    },
    Validate {
        #[arg(long, default_value = "tailcheck.toml")]
        config: PathBuf,
    },
    Analyze {
        #[arg(long, default_value = "tailcheck.toml")]
        config: PathBuf,
        #[arg(long, conflicts_with = "dependence_tier")]
        assume_independent: bool,
        #[arg(long, value_enum)]
        dependence_tier: Option<DependenceTier>,
        #[arg(long, default_value_t = 100_000)]
        max_support: usize,
        #[arg(long, default_value_t = 100_000)]
        max_intermediate: usize,
        #[arg(long, default_value_t = 100_000)]
        max_operations: usize,
        #[arg(long, default_value_t = 1_000_000)]
        max_work: usize,
    },
    /// Quickly measure a running HTTP endpoint without creating a TOML model.
    Probe {
        #[arg(long)]
        url: String,
        #[arg(long, default_value_t = 1_000)]
        deadline_ms: u64,
        #[arg(long, default_value_t = 0.01)]
        miss_budget: f64,
        #[arg(long, default_value_t = 500)]
        requests: usize,
        #[arg(long, default_value_t = 10)]
        concurrency: usize,
        #[arg(long, default_value_t = 5_000)]
        timeout_ms: u64,
    },
    /// Compare two immutable Git revisions without modifying the worktree.
    Diff {
        #[arg(long, default_value = ".")]
        repo: PathBuf,
        #[arg(long)]
        base: String,
        #[arg(long)]
        head: String,
        #[arg(long, help = "Compare from the selected revisions' merge base")]
        merge_base: bool,
        #[arg(long, default_value = "tailcheck.toml")]
        config: PathBuf,
        #[arg(long, help = "Base-revision config path (defaults to --config)")]
        base_config: Option<PathBuf>,
        #[arg(long, help = "Head-revision config path (defaults to --config)")]
        head_config: Option<PathBuf>,
        #[arg(long, value_enum, default_value = "unrestricted")]
        dependence_tier: DependenceTier,
        #[arg(long, default_value_t = 100_000)]
        max_support: usize,
        #[arg(long, default_value_t = 100_000)]
        max_intermediate: usize,
        #[arg(long, default_value_t = 100_000)]
        max_operations: usize,
        #[arg(long, default_value_t = 1_000_000)]
        max_work: usize,
    },
}

/// Executes a parsed command; return value is the documented process exit code.
pub fn run(args: Args) -> u8 {
    let stdout = io::stdout();
    let mut out = stdout.lock();
    execute(args, &mut out)
}
/// Testable command handler with an injected output writer.
pub fn execute(args: Args, out: &mut impl Write) -> u8 {
    match args.command {
        Command::Init { path, force } => init(path, force, args.format, out),
        Command::Validate { config } => validate(config, args.format, out),
        Command::Analyze {
            config,
            assume_independent,
            dependence_tier,
            max_support,
            max_intermediate,
            max_operations,
            max_work,
        } => analyze(
            config,
            assume_independent,
            dependence_tier,
            Limits {
                max_support,
                max_intermediate,
                max_operations,
                max_work,
                max_joint_states: Limits::default().max_joint_states,
            },
            args.format,
            out,
        ),
        Command::Probe {
            url,
            deadline_ms,
            miss_budget,
            requests,
            concurrency,
            timeout_ms,
        } => probe::run(
            probe::Options {
                url: &url,
                deadline_ms,
                miss_budget,
                requests,
                concurrency,
                timeout_ms,
            },
            args.format,
            out,
        ),
        Command::Diff {
            repo,
            base,
            head,
            merge_base,
            config,
            base_config,
            head_config,
            dependence_tier,
            max_support,
            max_intermediate,
            max_operations,
            max_work,
        } => diff::run(
            diff::DiffOptions {
                repo,
                base,
                head,
                merge_base,
                config,
                base_config,
                head_config,
                tier: dependence_tier,
                limits: Limits {
                    max_support,
                    max_intermediate,
                    max_operations,
                    max_work,
                    max_joint_states: Limits::default().max_joint_states,
                },
            },
            args.format,
            out,
        ),
    }
}

fn aggregate_exit_codes(statuses: &[u8]) -> u8 {
    [3, 1, 4, 2, 0]
        .into_iter()
        .find(|code| statuses.contains(code))
        .unwrap_or(0)
}
fn init(path: PathBuf, force: bool, format: Format, out: &mut impl Write) -> u8 {
    let result = if force {
        fs::write(&path, STARTER)
    } else {
        use std::fs::OpenOptions;
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut f) => f.write_all(STARTER.as_bytes()),
            Err(e) => Err(e),
        }
    };
    match result {
        Ok(()) => {
            if matches!(format, Format::Json) {
                let _ = writeln!(
                    out,
                    r#"{{"schema_version":1,"created":true,"path":{}}}"#,
                    json_string(&path.display().to_string())
                );
            } else {
                let _ = writeln!(out, "Created {}", path.display());
            }
            0
        }
        Err(e) => {
            let d = Diagnostic {
                code: "TCCLI_INIT".into(),
                path: path.display().to_string(),
                message: e.to_string(),
            };
            emit_failure(format, &[d], out);
            3
        }
    }
}
#[derive(Serialize)]
struct EndpointResult<'a> {
    endpoint: &'a str,
    verdict: &'static str,
    evidence_tier: &'static str,
    lower: f64,
    upper: f64,
    budget: f64,
    latency_miss_lower: f64,
    latency_miss_upper: f64,
    unsuccessful_lower: f64,
    unsuccessful_upper: f64,
    assumptions: Vec<String>,
    dependency_evidence: Vec<DependencyEvidence<'a>>,
    diagnostics: Vec<String>,
}
#[derive(Clone, Serialize)]
struct DependencyEvidence<'a> {
    dependency: &'a str,
    provenance_kind: &'static str,
    provenance_source: &'a str,
    sample_count: u64,
    target_load_rps: f64,
    load_range_min_rps: f64,
    load_range_max_rps: f64,
}

fn classify_bounds(lower: f64, upper: f64, budget: f64) -> Result<&'static str, &'static str> {
    if !lower.is_finite()
        || !upper.is_finite()
        || !budget.is_finite()
        || lower < 0.0
        || lower > upper
        || upper > 1.0
        || !(0.0..=1.0).contains(&budget)
    {
        return Err("probability bounds must be finite, ordered, and within [0, 1]");
    }
    Ok(if upper <= budget {
        "PASS"
    } else if lower > budget {
        "FAIL"
    } else {
        "INCONCLUSIVE"
    })
}

fn endpoint_dependency_ids(
    endpoint: &tailcheck_ir::EndpointId,
    graph: &ExecutionGraph,
) -> BTreeSet<tailcheck_ir::DependencyId> {
    let mut ids = BTreeSet::new();
    let mut visited = BTreeSet::new();
    let mut pending = graph
        .roots
        .get(endpoint)
        .into_iter()
        .cloned()
        .collect::<Vec<_>>();
    while let Some(id) = pending.pop() {
        if !visited.insert(id.clone()) {
            continue;
        }
        if let Some(node) = graph.nodes.get(&id) {
            if let Operation::Call { contract } = &node.operation {
                ids.insert(contract.clone());
            }
            pending.extend(node.operation.child_ids().into_iter().cloned());
        }
    }
    ids
}

fn dependency_evidence<'a>(contract: &'a DependencyContract) -> DependencyEvidence<'a> {
    let (provenance_kind, provenance_source) = match &contract.provenance {
        Provenance::Synthetic { source } => ("synthetic", source.as_str()),
        Provenance::Empirical { source } => ("empirical", source.as_str()),
        Provenance::Measured { source } => ("measured", source.as_str()),
        Provenance::Configured { source } => ("configured", source.as_str()),
        Provenance::Inferred { source } => ("inferred", source.as_str()),
        Provenance::Manual { source } => ("manual", source.as_str()),
    };
    DependencyEvidence {
        dependency: contract.id.as_str(),
        provenance_kind,
        provenance_source,
        sample_count: contract.measurement.sample_count,
        target_load_rps: contract.load_rps,
        load_range_min_rps: contract.load_range.min_rps,
        load_range_max_rps: contract.load_range.max_rps,
    }
}
#[derive(Serialize)]
struct AnalysisOutput<'a> {
    schema_version: u32,
    valid: bool,
    analysis_performed: bool,
    endpoints: Vec<EndpointResult<'a>>,
}
fn analyze(
    path: PathBuf,
    independent: bool,
    dependence_tier: Option<DependenceTier>,
    limits: Limits,
    format: Format,
    out: &mut impl Write,
) -> u8 {
    let input = match read_config(&path) {
        Ok(v) => v,
        Err(e) => {
            let d = Diagnostic {
                code: "TCCLI_READ".into(),
                path: path.display().to_string(),
                message: e.to_string(),
            };
            emit_failure(format, &[d], out);
            return 3;
        }
    };
    let project = match parse_str(&input) {
        Ok(v) => v,
        Err(e) => {
            emit_failure(format, &e, out);
            return 3;
        }
    };
    let mut results = Vec::new();
    let mut statuses = Vec::new();
    for (id, slo) in &project.contracts.endpoints {
        let evidence = endpoint_dependency_ids(id, &project.graph)
            .iter()
            .filter_map(|dependency| project.contracts.dependencies.get(dependency))
            .map(dependency_evidence)
            .collect::<Vec<_>>();
        let missing_statistical_bounds = evidence
            .iter()
            .any(|item| matches!(item.provenance_kind, "empirical" | "measured"));
        let workload_profile_unmodeled = project
            .contracts
            .workloads
            .get(&slo.workload)
            .is_some_and(|workload| workload.profile.is_some());
        let selected_tier = dependence_tier.or(if independent {
            Some(DependenceTier::Independent)
        } else {
            None
        });
        let mut assumptions = vec![
            "outward-rounded f64 arithmetic encloses the supplied probability masses".to_string(),
            "the supplied dependency distributions apply throughout their declared load ranges"
                .to_string(),
        ];
        match selected_tier {
            Some(DependenceTier::Independent) => assumptions.push(
                "independent dependency outcomes, repeated executions, and stochastic choices are assumed".to_string(),
            ),
            Some(DependenceTier::ResourceGroup) => assumptions.push(
                "shared slowdown states and within-group conditional independence are modeled; dependence across resource groups remains unrestricted".to_string(),
            ),
            Some(DependenceTier::Unrestricted) => assumptions.push(
                "call dependence is unrestricted; direct sequence/parallel calls use event-level Frechet bounds".to_string(),
            ),
            None => assumptions.push(
                "no dependence tier was selected, so composition cannot be certified".to_string(),
            ),
        }
        if missing_statistical_bounds {
            assumptions.push(
                "empirical/measured samples lack confidence bounds; verdict widened to [0, 1]"
                    .into(),
            );
        }
        if workload_profile_unmodeled {
            assumptions.push("workload request mix is not represented in the operation graph; verdict widened to [0, 1]".into());
        }
        let result = match selected_tier {
            Some(DependenceTier::Independent) => evaluate_endpoint(
                id,
                slo,
                &project.graph,
                &project.contracts,
                Some(Dependence::Independent),
                limits,
            )
            .map(|(pmf, miss)| {
                (
                    miss,
                    pmf.latency_miss(slo.deadline_ms),
                    pmf.unsuccessful(),
                    "independent",
                )
            }),
            Some(DependenceTier::Unrestricted) => evaluate_unrestricted_direct_calls(
                id,
                slo,
                &project.graph,
                &project.contracts,
                limits,
            )
            .map(|bounds: EndpointBounds| {
                (
                    bounds.deadline_miss,
                    bounds.latency_miss,
                    bounds.unsuccessful,
                    "unrestricted",
                )
            }),
            Some(DependenceTier::ResourceGroup) => evaluate_resource_group_parallel_calls(
                id,
                slo,
                &project.graph,
                &project.contracts,
                limits,
            )
            .map(|bounds: EndpointBounds| {
                (
                    bounds.deadline_miss,
                    bounds.latency_miss,
                    bounds.unsuccessful,
                    "resource_group",
                )
            }),
            None => Err(tailcheck_analysis::AnalysisError::MissingIndependenceAssertion),
        };
        let row = match result {
            Ok((b, latency, unsuccessful, evidence_tier)) => {
                let uncertainty_requires_fallback =
                    missing_statistical_bounds || workload_profile_unmodeled;
                let (b, latency, unsuccessful) = if uncertainty_requires_fallback {
                    let full = tailcheck_analysis::ProbabilityBounds {
                        lower: 0.0,
                        upper: 1.0,
                    };
                    (full, full, full)
                } else {
                    (b, latency, unsuccessful)
                };
                let (verdict, verdict_diagnostics) =
                    match classify_bounds(b.lower, b.upper, slo.max_miss_probability) {
                        Ok(value) => (value, Vec::new()),
                        Err(message) => {
                            statuses.push(3);
                            ("INVALID", vec![message.to_string()])
                        }
                    };
                if verdict == "FAIL" {
                    statuses.push(1)
                } else if verdict == "INCONCLUSIVE" {
                    statuses.push(2)
                }
                EndpointResult {
                    endpoint: id.as_str(),
                    verdict,
                    evidence_tier,
                    lower: b.lower,
                    upper: b.upper,
                    budget: slo.max_miss_probability,
                    latency_miss_lower: latency.lower,
                    latency_miss_upper: latency.upper,
                    unsuccessful_lower: unsuccessful.lower,
                    unsuccessful_upper: unsuccessful.upper,
                    assumptions,
                    dependency_evidence: evidence,
                    diagnostics: verdict_diagnostics,
                }
            }
            Err(e) => {
                use tailcheck_analysis::AnalysisError;
                let verdict = match &e {
                    AnalysisError::Unsupported(_) => "UNSUPPORTED",
                    AnalysisError::Empty
                    | AnalysisError::InvalidProbability
                    | AnalysisError::InvalidMass(_)
                    | AnalysisError::MissingReference(_) => "INVALID",
                    _ => "INCONCLUSIVE",
                };
                statuses.push(match verdict {
                    "UNSUPPORTED" => 4,
                    "INVALID" => 3,
                    _ => 2,
                });
                EndpointResult {
                    endpoint: id.as_str(),
                    verdict,
                    evidence_tier: match selected_tier {
                        Some(DependenceTier::Independent) => "independent",
                        Some(DependenceTier::ResourceGroup) => "resource_group",
                        Some(DependenceTier::Unrestricted) => "unrestricted",
                        None => "unspecified",
                    },
                    lower: 0.0,
                    upper: 1.0,
                    budget: slo.max_miss_probability,
                    latency_miss_lower: 0.0,
                    latency_miss_upper: 1.0,
                    unsuccessful_lower: 0.0,
                    unsuccessful_upper: 1.0,
                    assumptions,
                    dependency_evidence: evidence,
                    diagnostics: vec![format!("{e:?}")],
                }
            }
        };
        results.push(row);
    }
    let status = aggregate_exit_codes(&statuses);
    let value = AnalysisOutput {
        schema_version: 1,
        valid: status < 3,
        analysis_performed: true,
        endpoints: results,
    };
    match format {
        Format::Json => {
            let _ = serde_json::to_writer(&mut *out, &value);
            let _ = writeln!(out);
        }
        Format::Text => {
            for e in &value.endpoints {
                let _ = writeln!(
                    out,
                    "{} {} [{:.8}, {:.8}] budget {:.8} ({})",
                    e.endpoint, e.verdict, e.lower, e.upper, e.budget, e.evidence_tier
                );
                for d in &e.diagnostics {
                    let _ = writeln!(out, "  {d}");
                }
            }
        }
    }
    status
}
fn read_config(path: &PathBuf) -> io::Result<String> {
    const MAX_BYTES: usize = 1_048_576;
    let file = fs::File::open(path)?;
    let mut bytes = Vec::new();
    file.take((MAX_BYTES + 1) as u64).read_to_end(&mut bytes)?;
    if bytes.len() > MAX_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "configuration exceeds 1 MiB",
        ));
    }
    String::from_utf8(bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}
fn validate(path: PathBuf, format: Format, out: &mut impl Write) -> u8 {
    let input = match read_config(&path) {
        Ok(v) => v,
        Err(e) => {
            let d = Diagnostic {
                code: "TCCLI_READ".into(),
                path: path.display().to_string(),
                message: format!("cannot read configuration: {e}"),
            };
            emit_failure(format, &[d], out);
            return 3;
        }
    };
    match parse_str(&input) {
        Ok(project) => {
            emit_success(format, &project, out);
            0
        }
        Err(errors) => {
            let unsupported = errors.iter().any(|d| d.code.contains("UNSUPPORTED"));
            emit_failure(format, &errors, out);
            if unsupported { 4 } else { 3 }
        }
    }
}
#[derive(Serialize)]
struct Success<'a> {
    schema_version: u32,
    valid: bool,
    analysis_performed: bool,
    endpoints: Vec<&'a str>,
    diagnostics: Vec<Diagnostic>,
}
#[derive(Serialize)]
struct Failure<'a> {
    schema_version: u32,
    valid: bool,
    analysis_performed: bool,
    diagnostics: &'a [Diagnostic],
}
fn emit_success(format: Format, p: &ValidatedProject, out: &mut impl Write) {
    match format {
        Format::Json => {
            let value = Success {
                schema_version: 1,
                valid: true,
                analysis_performed: false,
                endpoints: p.contracts.endpoints.keys().map(|id| id.as_str()).collect(),
                diagnostics: vec![],
            };
            let _ = serde_json::to_writer(&mut *out, &value);
            let _ = writeln!(out);
        }
        Format::Text => {
            let _ = writeln!(
                out,
                "Configuration valid. Built {} nodes for {} endpoints.",
                p.graph.nodes.len(),
                p.graph.roots.len()
            );
            let _ = writeln!(
                out,
                "No SLO analysis performed; validation is not evidence of SLO compliance."
            );
        }
    }
}
fn emit_failure(format: Format, errors: &[Diagnostic], out: &mut impl Write) {
    match format {
        Format::Json => {
            let value = Failure {
                schema_version: 1,
                valid: false,
                analysis_performed: false,
                diagnostics: errors,
            };
            let _ = serde_json::to_writer(&mut *out, &value);
            let _ = writeln!(out);
        }
        Format::Text => {
            for d in errors {
                let _ = writeln!(out, "{} {}: {}", d.code, d.path, d.message);
            }
        }
    }
}
fn json_string(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| String::from("\"\""))
}

const STARTER: &str = r#"schema_version = 1

[workloads.checkout]
load_rps = 100.0
background_rps = 0.0
deployment = "demo-v1"
traffic_class = "checkout"

[resource_groups.catalog]
name = "catalog database"


[dependencies.product]
workload = "checkout"
load_rps = 100.0
resource_group = "catalog"
outcomes = [[40, 0.995, "success"], [250, 0.005, "success"]]

[dependencies.product.load_range]
min_rps = 50.0
max_rps = 150.0

[dependencies.product.provenance]
kind = "synthetic"
source = "tailcheck init example"

[dependencies.product.measurement]
window = "synthetic fixture"
sample_count = 0

[dependencies.product.measurement.observed_load]
min_rps = 50.0
max_rps = 150.0


[endpoints.checkout]
workload = "checkout"
deadline_ms = 200
max_miss_probability = 0.01

[[endpoints.checkout.operations]]
kind = "call"
contract = "product"
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;
    #[test]
    fn verdict_bounds_require_finite_ordered_probabilities() {
        assert_eq!(classify_bounds(0.0, 0.01, 0.01), Ok("PASS"));
        assert_eq!(classify_bounds(0.011, 0.02, 0.01), Ok("FAIL"));
        assert_eq!(classify_bounds(0.009, 0.011, 0.01), Ok("INCONCLUSIVE"));
        assert_eq!(classify_bounds(0.01, 0.02, 0.01), Ok("INCONCLUSIVE"));
        assert!(classify_bounds(f64::NAN, 0.2, 0.3).is_err());
        assert!(classify_bounds(0.4, 0.3, 0.5).is_err());
        assert!(classify_bounds(0.0, 1.01, 0.5).is_err());
        assert!(classify_bounds(0.0, 0.1, f64::INFINITY).is_err());
    }
    #[test]
    fn cli_help_parses() {
        let a = Args::try_parse_from(["tailcheck", "--help"]);
        assert!(a.is_err());
    }
    #[test]
    fn init_refuses_existing_file() {
        let p =
            std::env::temp_dir().join(format!("tailcheck-existing-{}.toml", std::process::id()));
        fs::write(&p, "keep").unwrap();
        let code = execute(
            Args {
                format: Format::Text,
                command: Command::Init {
                    path: p.clone(),
                    force: false,
                },
            },
            &mut Vec::new(),
        );
        assert_eq!(code, 3);
        assert_eq!(fs::read_to_string(&p).unwrap(), "keep");
        let _ = fs::remove_file(p);
    }
    #[test]
    fn init_configuration_is_valid() {
        let p = tailcheck_dsl::parse_str(STARTER);
        assert!(p.is_ok());
    }
    #[test]
    fn analysis_json_is_explicit_and_missing_assumption_is_inconclusive() {
        let path =
            std::env::temp_dir().join(format!("tailcheck-analyze-{}.toml", std::process::id()));
        fs::write(&path, STARTER).unwrap();
        let mut output = Vec::new();
        let code = execute(
            Args {
                format: Format::Json,
                command: Command::Analyze {
                    config: path.clone(),
                    assume_independent: false,
                    dependence_tier: None,
                    max_support: 100_000,
                    max_intermediate: 100_000,
                    max_operations: 100_000,
                    max_work: 1_000_000,
                },
            },
            &mut output,
        );
        assert_eq!(code, 2);
        let value: serde_json::Value = serde_json::from_slice(&output).unwrap();
        assert_eq!(value["analysis_performed"], true);
        assert_eq!(value["endpoints"][0]["verdict"], "INCONCLUSIVE");
        assert!(value["endpoints"][0]["latency_miss_upper"].is_number());
        let _ = fs::remove_file(path);
    }

    #[test]
    fn analysis_resource_limit_cannot_produce_a_certified_verdict() {
        let path = std::env::temp_dir().join(format!(
            "tailcheck-analyze-work-limit-{}.toml",
            std::process::id()
        ));
        fs::write(&path, STARTER).unwrap();
        let mut output = Vec::new();
        let code = execute(
            Args {
                format: Format::Json,
                command: Command::Analyze {
                    config: path.clone(),
                    assume_independent: true,
                    dependence_tier: None,
                    max_support: 100_000,
                    max_intermediate: 100_000,
                    max_operations: 100_000,
                    max_work: 0,
                },
            },
            &mut output,
        );
        assert_eq!(code, 2);
        let value: serde_json::Value = serde_json::from_slice(&output).unwrap();
        assert_eq!(value["endpoints"][0]["verdict"], "INCONCLUSIVE");
        assert_ne!(value["endpoints"][0]["verdict"], "PASS");
        assert_ne!(value["endpoints"][0]["verdict"], "FAIL");
        assert!(
            value["endpoints"][0]["diagnostics"][0]
                .as_str()
                .unwrap()
                .contains("WorkLimit")
        );
        let _ = fs::remove_file(path);
    }
    #[test]
    fn certified_arithmetic_can_pass_with_explicit_assumption() {
        let path = std::env::temp_dir().join(format!(
            "tailcheck-analyze-explicit-{}.toml",
            std::process::id()
        ));
        fs::write(&path, STARTER).unwrap();
        let mut output = Vec::new();
        let code = execute(
            Args {
                format: Format::Json,
                command: Command::Analyze {
                    config: path.clone(),
                    assume_independent: true,
                    dependence_tier: None,
                    max_support: 100_000,
                    max_intermediate: 100_000,
                    max_operations: 100_000,
                    max_work: 1_000_000,
                },
            },
            &mut output,
        );
        assert_eq!(code, 0);
        let value: serde_json::Value = serde_json::from_slice(&output).unwrap();
        assert_eq!(value["analysis_performed"], true);
        assert_eq!(value["endpoints"][0]["verdict"], "PASS");
        assert!(value["endpoints"][0]["lower"].as_f64().unwrap() <= 0.005);
        assert!(value["endpoints"][0]["upper"].as_f64().unwrap() >= 0.005);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn unrestricted_fanout_reports_conditional_bounds_and_tier() {
        let path = std::env::temp_dir().join(format!(
            "tailcheck-unrestricted-{}.toml",
            std::process::id()
        ));
        let fixture = include_str!("../../../examples/valid/parallel_fan_out.toml");
        fs::write(&path, fixture).unwrap();
        let mut output = Vec::new();
        let code = execute(
            Args {
                format: Format::Json,
                command: Command::Analyze {
                    config: path.clone(),
                    assume_independent: false,
                    dependence_tier: Some(DependenceTier::Unrestricted),
                    max_support: 100_000,
                    max_intermediate: 100_000,
                    max_operations: 100_000,
                    max_work: 1_000_000,
                },
            },
            &mut output,
        );
        assert_eq!(code, 1);
        let value: serde_json::Value = serde_json::from_slice(&output).unwrap();
        let endpoint = &value["endpoints"][0];
        assert_eq!(endpoint["evidence_tier"], "unrestricted");
        assert_eq!(endpoint["verdict"], "FAIL");
        assert!(endpoint["lower"].as_f64().unwrap() <= 0.02);
        assert!(endpoint["upper"].as_f64().unwrap() >= 0.025);
        assert!(
            endpoint["assumptions"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item.as_str().unwrap().contains("Frechet bounds"))
        );
        let _ = fs::remove_file(path);
    }

    #[test]
    fn resource_group_tier_reports_shared_slowdown_ranges() {
        let path = std::env::temp_dir().join(format!(
            "tailcheck-resource-group-{}.toml",
            std::process::id()
        ));
        let fixture = include_str!("../../../examples/valid/shared_resource_groups.toml");
        fs::write(&path, fixture).unwrap();
        let mut output = Vec::new();
        let code = execute(
            Args {
                format: Format::Json,
                command: Command::Analyze {
                    config: path.clone(),
                    assume_independent: false,
                    dependence_tier: Some(DependenceTier::ResourceGroup),
                    max_support: 100_000,
                    max_intermediate: 100_000,
                    max_operations: 100_000,
                    max_work: 1_000_000,
                },
            },
            &mut output,
        );
        assert_eq!(code, 1);
        let value: serde_json::Value = serde_json::from_slice(&output).unwrap();
        let endpoint = &value["endpoints"][0];
        assert_eq!(endpoint["evidence_tier"], "resource_group");
        assert_eq!(endpoint["verdict"], "FAIL");
        assert!(endpoint["lower"].as_f64().unwrap() <= 0.02);
        assert!(endpoint["upper"].as_f64().unwrap() >= 0.05);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn resource_group_tier_bounds_a_dependency_spanning_groups() {
        let path =
            std::env::temp_dir().join(format!("tailcheck-multigroup-{}.toml", std::process::id()));
        let fixture = include_str!("../../../examples/valid/multi_resource_group_dependency.toml");
        fs::write(&path, fixture).unwrap();
        let mut output = Vec::new();
        let code = execute(
            Args {
                format: Format::Json,
                command: Command::Analyze {
                    config: path.clone(),
                    assume_independent: false,
                    dependence_tier: Some(DependenceTier::ResourceGroup),
                    max_support: 100_000,
                    max_intermediate: 100_000,
                    max_operations: 100_000,
                    max_work: 1_000_000,
                },
            },
            &mut output,
        );
        assert_eq!(code, 2);
        let value: serde_json::Value = serde_json::from_slice(&output).unwrap();
        let endpoint = &value["endpoints"][0];
        assert_eq!(endpoint["evidence_tier"], "resource_group");
        assert_eq!(endpoint["verdict"], "INCONCLUSIVE");
        assert!(endpoint["lower"].as_f64().unwrap() <= 0.0);
        assert!(endpoint["upper"].as_f64().unwrap() >= 1.0);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn unrestricted_headline_sequential_fixture_fails_conditionally() {
        let path = std::env::temp_dir().join(format!(
            "tailcheck-unrestricted-sequential-{}.toml",
            std::process::id()
        ));
        let fixture = include_str!("../../../examples/valid/checkout_regression.toml");
        fs::write(&path, fixture).unwrap();
        let mut output = Vec::new();
        let code = execute(
            Args {
                format: Format::Json,
                command: Command::Analyze {
                    config: path.clone(),
                    assume_independent: false,
                    dependence_tier: Some(DependenceTier::Unrestricted),
                    max_support: 100_000,
                    max_intermediate: 100_000,
                    max_operations: 100_000,
                    max_work: 1_000_000,
                },
            },
            &mut output,
        );
        assert_eq!(code, 1);
        let value: serde_json::Value = serde_json::from_slice(&output).unwrap();
        let endpoint = &value["endpoints"][0];
        assert_eq!(endpoint["evidence_tier"], "unrestricted");
        assert_eq!(endpoint["verdict"], "FAIL");
        assert!(endpoint["lower"].as_f64().unwrap() > 0.01);
        assert!(endpoint["upper"].as_f64().unwrap() >= 0.025);
        assert!((endpoint["upper"].as_f64().unwrap() - 0.025).abs() < 1e-12);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn unrestricted_headline_base_fixture_passes_conditionally() {
        let path = std::env::temp_dir().join(format!(
            "tailcheck-unrestricted-base-{}.toml",
            std::process::id()
        ));
        let fixture = include_str!("../../../examples/valid/single_dependency.toml");
        fs::write(&path, fixture).unwrap();
        let mut output = Vec::new();
        let code = execute(
            Args {
                format: Format::Json,
                command: Command::Analyze {
                    config: path.clone(),
                    assume_independent: false,
                    dependence_tier: Some(DependenceTier::Unrestricted),
                    max_support: 100_000,
                    max_intermediate: 100_000,
                    max_operations: 100_000,
                    max_work: 1_000_000,
                },
            },
            &mut output,
        );
        assert_eq!(code, 0);
        let value: serde_json::Value = serde_json::from_slice(&output).unwrap();
        let endpoint = &value["endpoints"][0];
        assert_eq!(endpoint["evidence_tier"], "unrestricted");
        assert_eq!(endpoint["verdict"], "PASS");
        assert!(endpoint["upper"].as_f64().unwrap() <= 0.01);
        let _ = fs::remove_file(path);
    }

    #[test]
    fn empirical_evidence_without_confidence_bounds_is_inconclusive() {
        let path = std::env::temp_dir().join(format!(
            "tailcheck-analyze-empirical-{}.toml",
            std::process::id()
        ));
        let config = STARTER
            .replace("kind = \"synthetic\"", "kind = \"empirical\"")
            .replace("sample_count = 0", "sample_count = 100");
        fs::write(&path, config).unwrap();
        let mut output = Vec::new();
        let code = execute(
            Args {
                format: Format::Json,
                command: Command::Analyze {
                    config: path.clone(),
                    assume_independent: true,
                    dependence_tier: None,
                    max_support: 100_000,
                    max_intermediate: 100_000,
                    max_operations: 100_000,
                    max_work: 1_000_000,
                },
            },
            &mut output,
        );
        assert_eq!(code, 2);
        let value: serde_json::Value = serde_json::from_slice(&output).unwrap();
        let endpoint = &value["endpoints"][0];
        assert_eq!(endpoint["verdict"], "INCONCLUSIVE");
        assert_eq!(endpoint["lower"], 0.0);
        assert_eq!(endpoint["upper"], 1.0);
        assert_eq!(
            endpoint["dependency_evidence"][0]["provenance_kind"],
            "empirical"
        );
        assert_eq!(endpoint["dependency_evidence"][0]["sample_count"], 100);
        assert!(
            endpoint["assumptions"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| { item.as_str().unwrap().contains("confidence bounds") })
        );
        let _ = fs::remove_file(path);
    }

    #[test]
    fn unmodeled_workload_mix_cannot_produce_a_certified_verdict() {
        let path = std::env::temp_dir().join(format!(
            "tailcheck-analyze-workload-profile-{}.toml",
            std::process::id()
        ));
        let config = STARTER.replace(
            "traffic_class = \"checkout\"",
            "traffic_class = \"checkout\"\n\n[workloads.checkout.profile]\nschema_version = 1\nrequest_mix = { standard = 1.0 }\n\n[workloads.checkout.profile.provenance]\nkind = \"configured\"\nsource = \"test\"",
        );
        fs::write(&path, config).unwrap();
        let mut output = Vec::new();
        let code = execute(
            Args {
                format: Format::Json,
                command: Command::Analyze {
                    config: path.clone(),
                    assume_independent: true,
                    dependence_tier: None,
                    max_support: 100_000,
                    max_intermediate: 100_000,
                    max_operations: 100_000,
                    max_work: 1_000_000,
                },
            },
            &mut output,
        );
        assert_eq!(code, 2);
        let value: serde_json::Value = serde_json::from_slice(&output).unwrap();
        let endpoint = &value["endpoints"][0];
        assert_eq!(endpoint["verdict"], "INCONCLUSIVE");
        assert_eq!(endpoint["lower"], 0.0);
        assert_eq!(endpoint["upper"], 1.0);
        let _ = fs::remove_file(path);
    }
}
