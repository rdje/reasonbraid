# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: `REASONBRAID-DOC-0261` (this commit).
- active_work_unit: `PEER-COLLAB` → frontier leaf: `.4.2.2.2` (`pending`).
- next_action: Implement and qualify ADR-037's bounded private redo record, protected cooperating reader and offline recovery under `.4.2.2.2`; `.4.2.2.3` qualifies the previous reader/rollback. The synthetic torn-pair probe confirms unusable material reaches the shipped reader's handshake. Follow `docs/adr/037-local-workload-identity-recovery.md`; shared private replacement, safe hex and macOS ACL refusal are already verified.
- in_flight_uncommitted: none.
- blockers: none for the next slice; client work still waits on DOC-0209 and the next batch push's remote CI.
