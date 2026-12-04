# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: `REASONBRAID-REPAIR-1813` — use shared UTC in Node journal claim and Empty dates.
- active_work_unit: `GENERATED-ARTIFACTS` → frontier leaf: `.6.17.5.34` (`pending`).
- next_action: Move Node mailbox attempt and transition dates to shared UTC with exact SQLite readback. Continue the rest of the dependency migration, schema inventory, clean checkpoint and authorized publication. FSMGen released its 2026-12-04 window at 19:15 UTC. Relay the pending SpecForge owner and next-window reply to FSMGen when it arrives.
