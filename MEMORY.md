# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: derive on read with `git log -1 --oneline`.
- active_work_unit: `PEER-COLLAB` → frontier `PEER-COLLAB.4.3.2.2.2.4.3.4.3.2.2` (`pending`).
- next_action: implement strict Rust staged-call metadata decoder matched to host policy. Original channel/hold/Dispatch/producer binding remains pending; child protocol1 still preparation-only.
- in_flight_uncommitted: none after this R0840 commit; select next from clean Git state.
- blockers: none for Rust call decoder.
