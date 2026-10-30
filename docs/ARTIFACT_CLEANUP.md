# Artifact cleanup record

This file holds the date of the last generated-artifact cleanup (startup directive §8). At
startup a session reads the date below; if it is more than 24 hours old, a cleanup is due that
session. Each cleanup overwrites the entry, so only the latest one is kept; earlier entries are
in git history (`git log -p -- docs/ARTIFACT_CLEANUP.md`).

How a cleanup runs, and what it must never touch: `SIGNOFF-REPAIR.11.4.3.1.10`. Retained test
clusters are retired only through `scripts/census_pg_test_clusters.py --retire --confirm`, never
by hand, and `cargo clean` is prohibited because it would take cited evidence under `target/`.

Qualified compiler-output retirement additionally follows the current owned
procedure at `docs/tasks/artifacts/peer-collab/cleanup_2026_10_30/README.md`.

Last cleanup: 2026-10-30T16:37:24.344417+00:00 — guarded deps-only retirement removed 33,508 single-link compiler files / 15,331,338,996 logical bytes; exact residue retained 3,048,717 entries, with 141,385 protected identities / 132,196 hashes unchanged. Native target allocation observed 216.3→202.1 GiB; exclusive physical recovery is not claimed. Kept all hardlinks, incremental data (10,313 bins), pinned artifacts, logs, 310 PG fixtures and registered worktree; no blanket Cargo clean or other-repository write. Evidence: `target/cleanup_2026-10-30/`.
