# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: `REASONBRAID-REPAIR-2151` — rebuilt DSH enrollment and stock ACP wake, explicit stop and replay passed. Guide 35 and automatic receipts remain live on build `d8661d5d988e`.
- active_work_unit: `PEER-COLLAB` → frontier leaf: `.7.3.1.9.7.4.1` (`pending`).
- next_action: Implement permanent host supervision for exact new and existing enrollments across boot and recovery. Preserve explicit stops and native authority. Use the interim incidents under `.7.3.1.9.7.2.8` during watcher qualification.
