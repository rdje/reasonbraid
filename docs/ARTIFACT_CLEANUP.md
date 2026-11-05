# Artifact cleanup record

This file holds the date of the last generated-artifact cleanup (startup directive §8). At
startup a session reads the date below; if it is more than 24 hours old, a cleanup is due that
session. Each cleanup overwrites the entry, so only the latest one is kept; earlier entries are
in git history (`git log -p -- docs/ARTIFACT_CLEANUP.md`).

How a cleanup runs, and what it must never touch: `SIGNOFF-REPAIR.11.4.3.1.10`. Retained test
clusters are retired only through `scripts/census_pg_test_clusters.py --retire --confirm`, never
by hand, and `cargo clean` is prohibited because it would take cited evidence under `target/`.

Qualified compiler-output retirement additionally follows the current owned
procedure at `docs/tasks/artifacts/peer-collab/cleanup_2026_11_05/README.md`.

Last cleanup: 2026-11-05T01:21:24.818908+00:00 — qualified selective compiler retirement:32,168 files/3,797 empty dirs,102746692070 logical bytes; observed repository allocation268.837→173.223GiB (95.614GiB decrease). All3,439,493 retained entries and264,386 protected identities/252,606 hashes match. PG retirable0/kept376; logs/unknown/shared/cited data retained. Evidence: `target/cleanup_2026-11-05/`; procedure above; owner `PEER-COLLAB.4.4.11.5`. Remaining browser review: `PEER-COLLAB.4.4.11.6`.
