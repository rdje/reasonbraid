# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: `REASONBRAID-REPAIR-1235` (resolve exact with git log -1).
- active_work_unit: `PEER-COLLAB` → frontier leaf: `.4.4.13.4.2.2.2.2.2.2.2.2.2.3.4` (`pending`).
- next_action: Diagnose/fix identity recovery Timeout at crates/reasonbraid-node/src/identity.rs:696 from retained fixture and focused native test. Then repair replay redispatch3.5; complete clean checkpoint3.6 follows both repairs. Keep original runtime ERROR/malformed-flags cause owners open.
- in_flight_uncommitted: none after this commit;16 focused guard controls and tiny native child consumed. Normal brief/clean/final census postconditions follow.
- blockers: four P1 causes remain open; clean72f7eed0 check rc2 fails identity recovery and replay (3 attempts versus4),03–08 not run. RAM policy now follows the director: three consecutive samples strictly above90%, each higher than previous; pressure flags/spikes/flat/falling readings alone do not abort or hold launch. Metric unchanged; receipt policy above90_three_increasing_v1. Evidence: target/checkpoint-retry_2026-11-05/retry-kef4r_4f/. macOS27.0.1/build26A434.
