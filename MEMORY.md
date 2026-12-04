# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: `REASONBRAID-REPAIR-1815` — use shared UTC in the Node fixed mailbox report journal.
- active_work_unit: `GENERATED-ARTIFACTS` → frontier leaf: `.6.17.5.36` (`pending`).
- next_action: Move Node controller retirement dates to shared UTC and preserve the original accepted-report join, first marker and replay. Continue dependency migration, schema inventory, clean checkpoint and authorized publication. Relay the pending SpecForge owner and next-window reply to FSMGen when it arrives.
