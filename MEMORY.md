# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: `REASONBRAID-REPAIR-2490` — verify both mailbox probes in the publication checkpoint fixture.
- active_work_unit: `PEER-COLLAB` → frontier leaf: `.4.6.2.7.6.8` (`active`).
- next_action: Restart the complete local checkpoint on the clean repaired tip, verify outgoing source history and export schemas on the same revision. Push and consume hosted checks, then resume unread wake recovery in `.7.2.14.10.8.2.1.3`. Keep shared enrollment paused.
