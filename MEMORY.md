# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: `REASONBRAID-REPAIR-1237` (resolve exact with git log -1).
- active_work_unit: `PEER-COLLAB` → frontier leaf: `.4.4.13.4.2.2.2.2.2.2.2.2.2.3.5.2` (`pending`).
- next_action: Independently reproduce valid same-clock replay with an imperfect RTT-derived offset; repair retry-window attribution, preserving admission/epoch/retry/unknown-outcome safety and history. Decompose journal/worker changes into safe slices if needed. Parent3.5 stays active; complete clean3.6 waits for this repair. Original runtime ERROR/malformed-flags cause owners stay open.
- in_flight_uncommitted: none after this commit; controlled replay RED/GREEN and children consumed. Normal brief/clean/final census postconditions follow.
- blockers: three P1 causes remain open. R1237 fixes controlled fixture clock domains,3 focused controls pass; it does NOT close original replay failure. Original same-host stub uses UTC, but measured offset4ms shifts a fresh cutoff across all3 old attempts. Do not misclassify this as solely mislabeled fixture time or hide it with client-derived clocks. Evidence: target/replay-repair_2026-11-05/clock-domain-u3msffm_/. Identity test fixed in5c4fb8d6; RAM rule above90_three_increasing_v1 committedbbb87bd7. Full CI remains incomplete.
