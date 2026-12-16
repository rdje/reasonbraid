# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: `REASONBRAID-REPAIR-2497` — verify tenant export with existing correction history.
- active_work_unit: `PEER-COLLAB` → frontier leaf: `.4.6.2.7.6.8` (`active`).
- next_action: Run the complete clean checkpoint and serial schema export on the combined repairs. The `b5d278fc` checkpoint passed Rust and Python and stopped in PostgreSQL at an incorrect foreign-tenant emptiness assertion. The corrected control passes with populated and empty foreign histories. Push through the normal gates and consume hosted Linux CI. Keep shared enrollment paused.
