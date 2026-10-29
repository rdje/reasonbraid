# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: derive on read with `git log -1 --oneline`.
- active_work_unit: `PEER-COLLAB` → frontier `PEER-COLLAB.4.3.3.4.2.2` (`pending`).
- next_action: Bind actual original ActiveGuestTask to private fixed-worker input. Read docs/decisions/2026-10-29_operator-tasks-must-carry-original-work.md and original guest control/config/frame/serial preparation plus strict Python protocol/size contracts before selecting handoff shape. R1021 TaskInput bounded exact JSON/exclusive read-only file custody passes, but data/hash/path do not prove original root. R1020 fixed diagnostic image passed three actual firmware/stdin inputs; protected task image selection/cancellation4.3–4.4, driver/host proof5, Worker/CLI6 and focused E2E7 remain. Preserve original cuts/first errors/source/VM/thread joins, no second root or work-selected command/config. Full verification separate, no push. CLEANUP-0003 done2026-10-29T16:57:46Z/0removed/304retained; next due2026-10-30T16:57:46Z. No other-repository writes/provider spend. DBIQNP discussion only; full PNT continues.
- in_flight_uncommitted: none after this leaf commit; original handoff leaf unstarted.
- blockers: none.
