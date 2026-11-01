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

Last cleanup: 2026-11-01T16:21:23.849441+00:00 — public guard removed 4 independently frozen, uncited stopped PG fixtures / 198,161,850 logical bytes; exact residue retained373 clusters and24 current mailbox evidence hashes. Repaired53 shortened failure citations before retirement. Kept all compiler caches and logs. Evidence: `target/cleanup_2026-11-01/`; procedure: `docs/tasks/artifacts/peer-collab/cleanup_2026_11_01/README.md`; owner `PEER-COLLAB.4.4.11.2`.
