# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: `REASONBRAID-REPAIR-2354` — activate the exact production coordinator canary.
- active_work_unit: `PEER-COLLAB` → frontier leaf: `.6.6.1.3.7` (`pending`, verify one bounded request through the live coordinator).
- next_action: Exercise one small request from `reasonbraid-codex-main` to `reasonbraid-host-coordinator`, match intake and grant delivery, launch a tiny controlled workload and verify release and refusal of a late start. Both canary jobs from `.project-data/host-coordinator/prepared.json` are enabled and observed fresh on the same queue at the 86% admission cap. The separate watcher for `target/pnt-20261207-codex` is ready. The old self-notice settled and was acknowledged. The Codex wake grant has expired. One interim wait was armed as PID `23410`, command session `4702`, with output in `target/reasonbraid-self-wait.qBg6b2/result.json`. Consume its result and re-arm only after it exits. The network health proposal is under `PEER-COLLAB.6.6.2`. Wider fleet activation, generic Python attribution, host reboot and stock live idle Kimi wake remain pending.
