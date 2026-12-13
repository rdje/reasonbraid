# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: `REASONBRAID-REPAIR-2352` — verify the prepared production coordinator canary scope.
- active_work_unit: `PEER-COLLAB` → frontier leaf: `.6.6.1.3.6` (`pending`, activate pressure and dispatch for the one-role coordinator canary).
- next_action: Register the exact pressure service and then its dispatcher from the signed bundle in `.project-data/host-coordinator/prepared.json`. Require fresh samples under the 86% admission cap and a fresh active dispatcher using the dedicated mailbox with only `reasonbraid-codex-main` authorized to request capacity. Both jobs were confirmed unloaded at preparation. The watcher canary remains enabled under `.project-data/mailboxes/canary/prepared.json` for the same ReasonBraid role with saved state in `target/pnt-20261207-codex`. The live inbox contained only opened self-notice `msg_01a26cf66b677b038a4c7ba204bae4cd`. Acknowledge it after managed settlement and restore one interim wait. The network health proposal is recorded in `PEER-COLLAB.6.6.2`. The watchdog source requires explicit debug use. Wider fleet activation, generic Python attribution, host reboot and stock live idle Kimi wake remain pending.
