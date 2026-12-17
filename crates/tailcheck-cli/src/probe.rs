use serde::Serialize;
use std::{
    io::Write,
    process::{Command, Stdio},
};

const MAX_REQUESTS: usize = 5_000;
const MAX_CONCURRENCY: usize = 16;
const BATCH_SIZE: usize = 16;
const WILSON_Z_95: f64 = 1.959_963_984_540_054;

pub struct Options<'a> {
    pub url: &'a str,
    pub deadline_ms: u64,
    pub miss_budget: f64,
    pub requests: usize,
    pub concurrency: usize,
    pub timeout_ms: u64,
}

#[derive(Serialize)]
struct ProbeResult {
    schema_version: u32,
    probe_performed: bool,
    requests: usize,
    successful_requests: usize,
    failed_requests: usize,
    deadline_misses: usize,
    observed_miss_rate: f64,
    miss_rate_wilson_95: Interval,
    miss_budget: f64,
    deadline_ms: u64,
    latency_ms: LatencySummary,
    verdict: &'static str,
    limitations: &'static str,
}

#[derive(Serialize)]
struct Interval {
    lower: f64,
    upper: f64,
}

#[derive(Serialize)]
struct LatencySummary {
    p50: f64,
    p95: f64,
}

struct Sample {
    latency_ms: f64,
    successful: bool,
}

pub fn run(options: Options<'_>, json: super::Format, out: &mut impl Write) -> u8 {
    if let Err(message) = validate(&options) {
        let _ = writeln!(out, "error: {message}");
        return 3;
    }
    if !Command::new(curl_binary())
        .arg("--version")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
    {
        let _ = writeln!(
            out,
            "error: curl is required for `tailcheck probe` (install curl and retry)"
        );
        return 3;
    }

    let mut samples = Vec::with_capacity(options.requests);
    let discard = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let timeout_seconds = format!("{:.3}", options.timeout_ms as f64 / 1_000.0);
    for first in (0..options.requests).step_by(BATCH_SIZE) {
        let count = (options.requests - first).min(BATCH_SIZE);
        let mut command = Command::new(curl_binary());
        command
            .args([
                "--silent",
                "--max-time",
                &timeout_seconds,
                "--parallel",
                "--parallel-max",
            ])
            .arg(options.concurrency.to_string());
        for _ in 0..count {
            command
                .args([
                    "--output",
                    discard,
                    "--write-out",
                    "%{time_total} %{http_code}\n",
                ])
                .arg(options.url);
        }
        let output = match command
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output()
        {
            Ok(output) => output,
            Err(_) => {
                let _ = writeln!(out, "error: could not start curl");
                return 3;
            }
        };
        let text = String::from_utf8_lossy(&output.stdout);
        let mut parsed = 0usize;
        for line in text.lines() {
            let mut fields = line.split_whitespace();
            let Some(seconds) = fields.next().and_then(|value| value.parse::<f64>().ok()) else {
                continue;
            };
            let status = fields
                .next()
                .and_then(|value| value.parse::<u16>().ok())
                .unwrap_or(0);
            let latency_ms = if seconds.is_finite() && seconds >= 0.0 {
                seconds * 1_000.0
            } else {
                options.timeout_ms as f64
            };
            samples.push(Sample {
                latency_ms,
                successful: (200..300).contains(&status),
            });
            parsed += 1;
        }
        for _ in parsed..count {
            samples.push(Sample {
                latency_ms: options.timeout_ms as f64,
                successful: false,
            });
        }
    }

    let failures = samples.iter().filter(|sample| !sample.successful).count();
    let deadline_misses = samples
        .iter()
        .filter(|sample| !sample.successful || sample.latency_ms > options.deadline_ms as f64)
        .count();
    let observed = deadline_misses as f64 / samples.len() as f64;
    let interval = wilson_interval(deadline_misses, samples.len());
    let verdict = if interval.upper <= options.miss_budget {
        ("WITHIN_BUDGET_IN_THIS_PROBE", 0)
    } else if interval.lower > options.miss_budget {
        ("OVER_BUDGET_IN_THIS_PROBE", 1)
    } else {
        ("INCONCLUSIVE", 2)
    };
    let mut latencies = samples
        .iter()
        .map(|sample| sample.latency_ms)
        .collect::<Vec<_>>();
    latencies.sort_by(f64::total_cmp);
    let result = ProbeResult {
        schema_version: 1,
        probe_performed: true,
        requests: samples.len(),
        successful_requests: samples.len() - failures,
        failed_requests: failures,
        deadline_misses,
        observed_miss_rate: observed,
        miss_rate_wilson_95: interval,
        miss_budget: options.miss_budget,
        deadline_ms: options.deadline_ms,
        latency_ms: LatencySummary {
            p50: percentile(&latencies, 0.50),
            p95: percentile(&latencies, 0.95),
        },
        verdict: verdict.0,
        limitations: "short endpoint probe only; results describe this run and do not replace representative load tests or a dependency model",
    };
    match json {
        super::Format::Json => {
            if serde_json::to_writer(&mut *out, &result).is_err() || writeln!(out).is_err() {
                return 3;
            }
        }
        super::Format::Text => {
            let _ = writeln!(
                out,
                "Requests: {} ({} successful, {} failed)",
                result.requests, result.successful_requests, result.failed_requests
            );
            let _ = writeln!(
                out,
                "Latency: p50 {:.1} ms, p95 {:.1} ms",
                result.latency_ms.p50, result.latency_ms.p95
            );
            let _ = writeln!(
                out,
                "Deadline misses: {}/{} ({:.2}%; 95% Wilson interval {:.2}%–{:.2}%)",
                result.deadline_misses,
                result.requests,
                result.observed_miss_rate * 100.0,
                result.miss_rate_wilson_95.lower * 100.0,
                result.miss_rate_wilson_95.upper * 100.0
            );
            let _ = writeln!(
                out,
                "Result: {} (budget {:.2}%)",
                result.verdict,
                result.miss_budget * 100.0
            );
            let _ = writeln!(
                out,
                "Screening only: this short probe is not a representative load test or a dependency model."
            );
        }
    }
    verdict.1
}

fn validate(options: &Options<'_>) -> Result<(), &'static str> {
    let url = options.url.to_ascii_lowercase();
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("--url must start with http:// or https://");
    }
    if options.url.len() > 1_024 {
        return Err("--url must be 1024 bytes or shorter");
    }
    let authority = options
        .url
        .split_once("://")
        .map(|(_, rest)| rest.split('/').next().unwrap_or_default())
        .unwrap_or_default();
    if authority.contains('@') {
        return Err("credentials in --url are not supported; use a public test endpoint");
    }
    if options.requests == 0 || options.requests > MAX_REQUESTS {
        return Err("--requests must be between 1 and 5000");
    }
    if options.concurrency == 0 || options.concurrency > MAX_CONCURRENCY {
        return Err("--concurrency must be between 1 and 16");
    }
    if options.deadline_ms == 0
        || options.timeout_ms < options.deadline_ms
        || options.timeout_ms > 120_000
    {
        return Err("--timeout-ms must be at least --deadline-ms and at most 120000");
    }
    if !options.miss_budget.is_finite() || !(0.0..=1.0).contains(&options.miss_budget) {
        return Err("--miss-budget must be between 0 and 1");
    }
    Ok(())
}

fn curl_binary() -> &'static str {
    if cfg!(windows) { "curl.exe" } else { "curl" }
}

fn percentile(sorted: &[f64], quantile: f64) -> f64 {
    let index = ((sorted.len() as f64 * quantile).ceil() as usize).saturating_sub(1);
    sorted[index.min(sorted.len().saturating_sub(1))]
}

fn wilson_interval(successes: usize, total: usize) -> Interval {
    let n = total as f64;
    let p = successes as f64 / n;
    let z2 = WILSON_Z_95 * WILSON_Z_95;
    let denominator = 1.0 + z2 / n;
    let center = (p + z2 / (2.0 * n)) / denominator;
    let margin = WILSON_Z_95 * ((p * (1.0 - p) / n + z2 / (4.0 * n * n)).sqrt()) / denominator;
    Interval {
        lower: (center - margin).max(0.0),
        upper: (center + margin).min(1.0),
    }
}
