# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: derive on read with `git log -1 --oneline`.
- active_work_unit: `PEER-COLLAB` → frontier `PEER-COLLAB.4.3.2.2.2.4.3.4.2.2` (`pending`).
- next_action: original guest FIFO reader/duplicate descriptor, inherited cut/cancel and factory/read/close state coordination; use live input guard, preserve original pending VM cleanup before source close, no new callback masking. Actual Node per-call broker/grants later.
- in_flight_uncommitted: none after this R0837 commit; select original FIFO owner/read-close coordination from clean Git state.
- blockers: none for original FIFO owner.
