# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: `REASONBRAID-REPAIR-1818` — carry shared UTC through Node clock correction.
- active_work_unit: `GENERATED-ARTIFACTS` → frontier leaf: `.6.17.5.39` (`pending`).
- next_action: Move mailbox budget window and cutoff arithmetic to shared UTC with checked wall-clock ranges. Continue dependency migration, schema inventory, clean checkpoint and authorized publication. Relay the pending SpecForge owner and next-window reply to FSMGen when it arrives.
