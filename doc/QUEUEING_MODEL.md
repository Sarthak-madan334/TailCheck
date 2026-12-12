# M6 load-aware approximation

## Scope

M1–M5 use matched fixed-load contracts and expected downstream call counts. For dependency j: lambda=background+sum(endpoint rate × expected calls); rho=lambda E[S]. M/G/1 assumes Poisson arrivals, iid service, one FCFS server, steady state and rho<1.

## Design

Pollaczek–Khinchine mean wait: E[Wq]=lambda E[S²]/(2(1-rho)). Service time differs from response time that already includes queueing. Formula gives mean, not p99. rho>=1 is unstable. Bursty fan-out and retry feedback can invalidate assumptions.

## Acceptance and status

Illustration: endpoint 100 RPS, background 50, deterministic service 2ms; one call: 150RPS/rho .30/mean wait .43ms; three calls: 350RPS/rho .70/2.33ms. Synthetic mean example only. Validate against independent simulator at several loads.


## M/G/1 assumptions

The Pollaczek–Khinchine formula estimates mean queue wait for one FCFS server with Poisson arrivals, independent identically distributed service times, a stationary workload, and utilization below one. It uses the service-time first and second moments. It does not directly calculate a response-time percentile.

## Load and stability

For arrival rate `lambda` and mean service time `E[S]`, utilization is `rho = lambda E[S]`. As utilization approaches one, mean queue wait grows sharply. If utilization is at least one, the queue is unstable under this model. Fan-out and retries raise downstream arrival rates and can invalidate measurements taken at a lower load.

## Limits

Bursty traffic, correlated fan-out, multiple servers, priority scheduling, cancellations, and retry feedback need other models or explicit caveats. M1 checks a declared load range but has no queueing calculation. A future queue estimate must be labelled by assumptions and must not be presented as p99 proof.
