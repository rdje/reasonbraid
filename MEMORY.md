# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: REASONBRAID-POLICY-0004 (this commit).
- active_work_unit: `GENERATED-ARTIFACTS` → frontier `.2.3` (`pending`).
- next_action: Migrate current channel-message/work-payload outputs under `.2.3`, then historical replay and distribution; proof/source snapshots `.3`, retrieval/history `.4.1`/`.4`, warning repair `.6.1` and full verification `.6`. Resume saved PEER-COLLAB rotation-preview repair afterward.
- in_flight_uncommitted: None after this commit.
- blockers: Publication held by artifact remediation/history review. Published rewrite needs explicit coordination and preserved ledger retrieval. Other repositories and submodules remain read-only.
