# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: `REASONBRAID-REPAIR-2414` — support exact requester withdrawal and one bounded shared grant during a measured capacity hold.
- active_work_unit: `PEER-COLLAB` → frontier leaf: `.7.2.13.2` (`active`, dispatcher activation).
- next_action: Verify the signed dispatcher and exact queue, confirm there are no held grants, reload only the dispatcher, and verify fresh live scheduling and intake with the existing RGX and PGEN requests. Their original requested peaks still require sufficient measured headroom. PGEN's first live launch requires single-group custody. RGX's automatic wake pairing remains owned by `PEER-COLLAB.7.3.1.9.7.2.6`.
