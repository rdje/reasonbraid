# Artifact cleanup record

This file holds the date of the last generated-artifact cleanup (startup directive §8). At
startup a session reads the date below; if it is more than 24 hours old, a cleanup is due that
session. Each cleanup overwrites the entry, so only the latest one is kept; earlier entries are
in git history (`git log -p -- docs/ARTIFACT_CLEANUP.md`).

How a cleanup runs, and what it must never touch: `SIGNOFF-REPAIR.11.4.3.1.10`. Retained test
clusters are retired only through `scripts/census_pg_test_clusters.py --retire --confirm`, never
by hand, and `cargo clean` is prohibited because it would take cited evidence under `target/`.

Qualified compiler-output retirement additionally follows the current owned
procedure at `docs/tasks/artifacts/peer-collab/cleanup_2026_10_31/README.md`.

Last cleanup: 2026-10-31T16:03:54.713306+00:00 — guarded deps-only retirement removed 10,830 single-link compiler files / 14,224,731,881 logical bytes; exact residue retained 3,078,983 entries, with 238,833 protected identities / 228,056 hashes unchanged. Native target allocation observed 223.5→210.4 GiB (13.16 GiB decrease), without exclusive physical-recovery attribution. Kept hardlinks, incremental data (10,334 bins), pinned outputs, logs, all365 PG fixtures and registered worktree. Evidence: `target/cleanup_2026-10-31/`; owner `PEER-COLLAB.4.4.11.1`.
