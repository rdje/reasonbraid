# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: `REASONBRAID-REPAIR-1236` (resolve exact with git log -1).
- active_work_unit: `PEER-COLLAB` → frontier leaf: `.4.4.13.4.2.2.2.2.2.2.2.2.2.3.5` (`pending`).
- next_action: Diagnose/fix replay redispatch at crates/reasonbraid-node/tests/worker_dead_letter.rs:253 (attempts3 versus4). Compare actual cached-decision refresh/record_command contracts with retained fixture; do not weaken stale-decision safety. Complete clean checkpoint3.6 follows; original runtime ERROR/malformed-flags causes stay open.
- in_flight_uncommitted: none after this commit; identity diagnostic and focused native test/children consumed. Normal brief/clean/final census postconditions follow.
- blockers: three P1 causes remain open; complete CI pending. Identity failure is a test readiness protocol defect: one-thread libtest prefixes the marker, defeating exact-line detection; newline framing repairs it and six-boundary test passes0.68s. Evidence: target/identity-repair_2026-11-05/readiness-r4ic4gte/. RAM policy remains above90_three_increasing_v1; cache-excluding usage and pressure recorded separately. macOS27.0.1/build26A434.
