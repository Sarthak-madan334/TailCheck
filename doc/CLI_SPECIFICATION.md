# Planned CLI

## Scope

Commands: init, validate, scan, diff, explain; replay M5; calibrate M6; benchmark. Text output includes endpoint, verdict, interval, budget, load match, evidence tier, assumptions and spans. JSON is schema-versioned.

## Design

Exit codes: 0 PASS, 1 FAIL, 2 INCONCLUSIVE, 3 INVALID INPUT, 4 UNSUPPORTED CODE. Aggregate precedence 3>1>4>2>0. CI may block 2/4 but cannot relabel them.

## Acceptance and status

Commands and install steps are not implemented. Freeze exact schema/options with integration fixtures before release.
