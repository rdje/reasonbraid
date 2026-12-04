# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: `REASONBRAID-REPAIR-1819` — use shared UTC for mailbox budget windows and cutoffs.
- active_work_unit: `GENERATED-ARTIFACTS` → frontier leaf: `.6.17.5.40` (`pending`).
- next_action: Move local mailbox root creation and hold dates to shared UTC while preserving historical reads and retained host deadlines. Continue dependency migration, schema inventory, clean checkpoint and authorized publication. Relay the pending SpecForge owner and next-window reply to FSMGen when it arrives.
