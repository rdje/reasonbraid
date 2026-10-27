# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: derive on read with `git log -1 --oneline`.
- active_work_unit: `PEER-COLLAB` → frontier `PEER-COLLAB.4.3.2.2.2.4.3.4.4.4.2` (`pending`).
- next_action: Compose original VM execution with retained GuestBrokerTurn stop/join and actual pending-child cleanup before outer inputs close; fixed-main wiring follows in .4.3. R0890 consumes original execution receipt before broker thread start and retains its exchange/errors. Native FileIO copies fix the cross-thread SIGINT acquisition gap; standard-handler main startup defers SIGINT through acknowledgement. Fixed main still prepares only. Native4.4 rights/inheritance/clock/profile before opt-in; fullCI/freshAPI38.3 and remote38.4 later. Follow streamlined COMMIT.md.
- in_flight_uncommitted: none after R0890 normal commit; no background verification.
- blockers: none.
