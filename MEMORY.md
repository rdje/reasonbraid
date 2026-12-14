# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: `REASONBRAID-REPAIR-2424` — verify both peers' exited resources and exact request cancellation.
- active_work_unit: `PEER-COLLAB` → frontier leaf: `.7.2.14.5` (`pending`, prolonged measured-memory scheduler hold).
- next_action: Exercise and fix the case where a fitting peer remains blocked behind a protected request whose peak exceeds measured headroom. Both live peers exited. Their requests are cancelled, no assigned `rb` processes remain, and the queue is empty. Continue with frontend exit evidence in `.7.3.1.9.7.4.5.3.1.3`, exact queue cleanup in `.7.2.14.4.3.1`, and the shared CLI update in `.7.2.14.4.2`.
