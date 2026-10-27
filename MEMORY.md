# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: derive on read with `git log -1 --oneline`.
- active_work_unit: `PEER-COLLAB` → frontier `PEER-COLLAB.4.3.2.2.2.4.3.4.3.4.2` (`pending`).
- next_action: fixed isolated source producer entrypoint. Capture earliest clock before first read; parse SourceFixtureOffer, receive actual capsule on borrowed stdio1 before ParentWatch/queries/exec, paired FixtureWorkerSession binding, original dispatch/completion only after Session and capsule cleanup; detach stdio wrapper every exit. Reuse existing harness_fixture_worker loop contracts; legacy CLI unchanged.
- in_flight_uncommitted: none after this completed R0865 commit; no verification running.
- blockers: none for source producer entrypoint; Rust preparation/launch/broker publication and positive VM/provider/native4.4 remain later.
