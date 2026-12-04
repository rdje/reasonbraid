# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: `REASONBRAID-REPAIR-1814` — use shared UTC in the Node mailbox attempt journal.
- active_work_unit: `GENERATED-ARTIFACTS` → frontier leaf: `.6.17.5.35` (`pending`).
- next_action: Move Node fixed report timestamps to shared UTC while preserving SQLite dates, settlement and outbox replay. Continue dependency migration, schema inventory, clean checkpoint and authorized publication. Relay the pending SpecForge owner and next-window reply to FSMGen when it arrives.
