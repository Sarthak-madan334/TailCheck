# Prior art and competing approaches

These records were checked against publisher, author, conference or arXiv pages on 12 December 2026. The list is not exhaustive and overlap does not establish novelty. TailCheck should make no first-of-kind claim.

| Work | Verified record and relevance | Relation to TailCheck |
|---|---|---|
| Pegasus | Boris Sedlak, Milos Gravara, Victor Casamayor Pujol, Stefan Nastic, Schahram Dustdar. “Pegasus: Probabilistic Performance Guarantees for On-Demand Provisioning of Service Compositions.” arXiv:2612.06197 (2026 preprint). [arXiv](https://arxiv.org/abs/2612.06197) | Composes performance bounds from isolated service benchmarks while modeling queueing and uncertainty. Strong overlap in end-to-end probabilistic performance analysis; target workflow/evidence differs and needs careful comparison. |
| AGAR | Saarth Deshpande, Neeraja J. Yadwadkar, Venkat Arun. “Agar: What-If Analysis for Microservice Applications.” arXiv:2610.36636 (2026 preprint). [arXiv](https://arxiv.org/abs/2610.36636) | Composes learned component bounds for counterfactual SLO feasibility/resource allocation and performance debugging. Clearly relevant prior art. |
| CALLIGATOR | “Critical Path Guided Decision Making with CALLIGATOR.” ACM SIGCOMM 2026, pp. 1663–1676, DOI [10.1145/3789240.3829103](https://doi.org/10.1145/3789240.3829103). | Trace-derived dependency graph, critical path, tail bottleneck analysis and what-if resource decisions. Strong overlap in change-impact reasoning, with a trace-based approach. |
| PROPER | “Probabilistic program performance analysis with confidence intervals.” Information and Software Technology 156 (April 2023), article 107143, DOI [10.1016/j.infsof.2022.107143](https://doi.org/10.1016/j.infsof.2022.107143). | Synthesizes parametric Markov-chain models from Java code and logs, deriving performance confidence intervals. Overlaps in probabilistic code-level performance analysis and uncertainty. |
| Sage | Yu Gan, Mingyu Liang, Sundar Dev, David Lo, Christina Delimitrou. “Sage: Practical & Scalable ML-Driven Performance Debugging in Microservices.” ASPLOS 2021, DOI [10.1145/3445814.3446700](https://doi.org/10.1145/3445814.3446700). [Google Research](https://research.google/pubs/sage-practical-scalable-ml-driven-performance-debugging-in-microservices/) | Online ML-driven root-cause analysis and corrective action for microservices, rather than contract-driven pre-merge verification. |
| CRISP | Zhizhou Zhang, Murali Krishna Ramanathan, Prithvi Raj, Abhishek Parwal, Timothy Sherwood, Milind Chabbi. “CRISP: Critical Path Analysis of Large-Scale Microservice Architectures.” USENIX ATC 2022, pp. 655–672. [USENIX](https://www.usenix.org/conference/atc22/presentation/zhang-zhizhou) | Trace-based critical-path analysis, endpoint diagnosis, anomaly detection and capacity planning. Relevant to diagnostics and blast radius. |

## Engineering tools to study

Ruff and tree-sitter provide parser options; Kani, Loom and Miri offer Rust verification/testing techniques; Antithesis supports system-level testing; egg explores equality saturation and rewriting. These are not direct substitutes for TailCheck. Check current versions, licenses and capabilities before selecting dependencies.

## Name status

The exact crates.io API lookup was inaccessible in this check, and search did not establish whether the exact crate name is available. Treat TailCheck as provisional. Before release, query the registry directly and check hyphen/underscore collisions. No reservation or publication was attempted.


## How to read this survey

The listed work overlaps with parts of TailCheck, including probabilistic service composition, trace-based critical path analysis, performance debugging, and confidence intervals. The projects use different inputs and goals, so comparisons should name the specific capability rather than claim direct equivalence. The list is selective and does not establish novelty.

## Research questions

Compare each method on its source of workload evidence, representation of code behavior, queueing assumptions, treatment of dependence, uncertainty bounds, change workflow, runtime cost, and validation method. Check primary papers and project pages before relying on publication details or feature claims.

## Product positioning

TailCheck's intended contribution is a local change-review workflow grounded in explicit load-scoped contracts and visible assumptions. Similarity to prior tools is a reason for a precise evaluation, not a reason to claim that the problem is already solved or that TailCheck is first.
