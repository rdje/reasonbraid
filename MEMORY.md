# MEMORY — resume pointer (layer A; overwrite-only)

## Current state (OVERWRITE this block each update — do not append)

- latest_commit: REASONBRAID-POLICY-0048 (this commit).
- active_work_unit: `GENERATED-ARTIFACTS` → frontier `.3.2.3.3.10.3.2` (`pending`).
- next_action: Migrate adjudication repair PG archive custody, collector bridge and worker usage under .3.2.3.3.10.3.2. Source-only capture/target archive .10.3.1 is complete. Baseline writer/sealer target custody .10.2 is complete. Exact original source recipe .10.1 is complete; retain the archive until its consumer closure completes. Prune .9 source/consumer migration and archive removal are complete. Remaining patch families (prune-window, fcntl, retry), expectation/baseline classification .3.2.4/.3.2.5, response strictness .2.6, historical retrieval/rewrite .4.1/.4, warnings .6.1, locality .6.2 and full verification .6 follow. Resume saved PEER-COLLAB rotation-preview repair afterward.
- in_flight_uncommitted: None after this commit.
- blockers: Publication held by artifact remediation/history review. Published rewrite needs explicit coordination.
