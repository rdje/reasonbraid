# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: derive on read with `git log -1 --oneline`.
- active_work_unit: `PEER-COLLAB` → frontier `PEER-COLLAB.4.3.3.4.2.2.2` (`pending`).
- next_action: Wire fixed task startup receiver and original once-only private handoff. Read docs/decisions/2026-10-29_operator-tasks-must-carry-original-work.md and parent4.2.2, original serial worker/startup/control/clock/receiver ownership and limits before edits. R1022 actual ActiveGuestTask/control retains original TaskOrigin, fresh original check and recovery; legacy worker preparation rejects task-bearing control. task_input_frames only data, no write/once-send/permit: protocol4 chunks1500 bytes/hex, at most22, each4096 limit. Strict original scope/sequence/offset/total/cut and exact bounded assembly must precede TaskInput. R1021 data/file owner and R1020 same-image native firmware/stdin diagnostic pass. Actual handoff4.2.2.2, protected program/selection/cancellation4.3–4.4, driver/host proof5, Worker/CLI6/E2E7 remain; full verification separate. Source map reviewed9/audit294, no task runtime promotion. Preserve original cuts/first errors/root/source/VM/thread joins; no second root or work-selected command/config. Cleanup next due2026-10-30T16:57:46Z. Full PNT; DBIQNP discussion only.
- in_flight_uncommitted: none after this leaf commit; actual startup receiver unstarted.
- blockers: none.
