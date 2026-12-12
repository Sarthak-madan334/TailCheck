# M6 load-aware approximation

## Scope

M1–M5 use matched fixed-load contracts and expected downstream call counts. For dependency j: lambda=background+sum(endpoint rate × expected calls); rho=lambda E[S]. M/G/1 assumes Poisson arrivals, iid service, one FCFS server, steady state and rho<1.

## Design

Pollaczek–Khinchine mean wait: E[Wq]=lambda E[S²]/(2(1-rho)). Service time differs from response time that already includes queueing. Formula gives mean, not p99. rho>=1 is unstable. Bursty fan-out and retry feedback can invalidate assumptions.

## Acceptance and status

Illustration: endpoint 100 RPS, background 50, deterministic service 2ms; one call: 150RPS/rho .30/mean wait .43ms; three calls: 350RPS/rho .70/2.33ms. Synthetic mean example only. Validate against independent simulator at several loads.
