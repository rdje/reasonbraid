# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: REASONBRAID-REPAIR-1662 (parent a322710c). Retained reload replaces prepared builds, keeps the database, and restores the old compatible build after a failed startup. Isolated checks pass.
- active_work_unit: `PEER-COLLAB` → frontier leaf `PEER-COLLAB.4.6.2.6.7` pending.
- next_action: Implement default-on sender read receipts. Use one operator-side retained restart to adopt reload and run the live subscription test `.4.6.2.6.3.2`. Long-unread checks and administrative notices are owned by `.4.6.2.6.8` and `.4.6.2.7.5`. Last artifact review 2026-12-01.
