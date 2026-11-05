# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: `REASONBRAID-REPAIR-1227` (resolve exact with git log -1).
- active_work_unit: `PEER-COLLAB` → frontier leaf: `.4.4.13.4.2.2.2.2.2.2.2.1.2.3.3.3.2` (`pending`).
- next_action: On the clean committed revision, run python3 -B scripts/project_env.py python3 -B scripts/guard_startup_diagnostic.py --banks 3 in the native host context. Consume actual preflight/bank statuses, full logs and immediate failure journals. It starts no bank without fresh stable RAM <=80% and stops only owned groups at86%/90%. Repair captured native causes before a complete checkpoint/rehearsal/push.
- in_flight_uncommitted: none after this commit; nine RAM controls and one native memory shadow check consumed. Normal commit/handoff postconditions follow.
- blockers: native runtime ERROR and original malformed-flags timeout remain unattributed. Latest native shadow input exceeds the RAM ceiling, so a fresh guarded attempt may refuse before launch. The earlier quiet window was released; no full bank is running or qualified.
