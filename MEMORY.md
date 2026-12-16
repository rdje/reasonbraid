# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: `REASONBRAID-REPAIR-2498` — finish fixture publication before changing the prepared profile.
- active_work_unit: `PEER-COLLAB` → frontier leaf: `.4.6.2.7.6.8` (`active`).
- next_action: Resolve the six remaining intermittent Python checkpoint failures under `.4.6.2.7.6.8.12`. The exact `436b8201` build and Rust gate passed. Its seven Python failures all passed on focused replay. The controlled writer race reproduced and passed after the fixture fix. Run the clean full checkpoint and schema export, push and consume hosted Linux CI. Keep shared enrollment paused.
