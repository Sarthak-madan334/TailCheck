# Validation methodology; no measured results

## Scope

Independent event simulator models arrivals, FCFS queues, service times, shared slowdowns, retries, bursty fan-out and saturation. Later test controlled FastAPI. Compare fan-out heuristic, independence-only, resource-group and unrestricted tiers.

## Design

Separate training/calibration/held-out by topology, seed, traffic and load. Report precision/recall, FPR/FNR, inconclusive/unsupported, coverage, risk error, bound violations, runtime and memory with denominators/CIs. Abstentions are not correct predictions.

## Acceptance and status

Tail ground truth needs adequate samples/repeated batches. Publish seeds, environment, failures and uncertainty. Never fabricate targets.


## Benchmark protocol

Benchmark only after a defined analyzer exists. Separate parser time, lowering time, graph validation, probability composition, and solver time. Generate cases by node count, graph depth, fan-out, PMF support, branch count, and dependence-state count. Report input sizes, compiler and machine details, warm-up policy, repetitions, medians, tail measurements, and peak memory.

## Correctness alongside speed

Every performance case should have a known semantic answer or an independent reference result. Include adversarial inputs near configured limits and report rejected cases separately. A faster result that changes outcomes, drops probability mass, or silently skips unsupported nodes is incorrect.

## Current evidence

Run the repeatable CLI microbenchmark from the repository root with a release binary:

```powershell
cargo build --release --locked -p tailcheck-cli
pwsh -File scripts/benchmark.ps1 -Executable target/release/tailcheck -Config examples/valid/single_dependency.toml -Runs 15 -Warmups 2
```

On Windows, pass `target/release/tailcheck.exe`. It checks that the JSON result is identical on every run, then reports median and p95 process wall time and the maximum sampled process working set. The 10 ms polling interval can miss short memory peaks; this is a comparative smoke benchmark, not a hard memory ceiling. Run on an otherwise idle machine and record OS, CPU, Rust version, commit, command, and output when publishing results. This one fixture does not justify a general speed or memory improvement claim; use the case matrix above for release-quality performance conclusions.

The harness establishes a repeatable measurement path, but a representative multi-case baseline and comparative results are still required before making performance claims.
