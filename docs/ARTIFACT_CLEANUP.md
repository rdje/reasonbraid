# Artifact cleanup record

This file holds the date of the last generated-artifact cleanup (startup directive §8). At
startup a session reads the date below; if it is more than 24 hours old, a cleanup is due that
session. Each cleanup overwrites the entry, so only the latest one is kept; earlier entries are
in git history (`git log -p -- docs/ARTIFACT_CLEANUP.md`).

How a cleanup runs, and what it must never touch: `SIGNOFF-REPAIR.11.4.3.1.10`. Retained test
clusters are retired only through `scripts/census_pg_test_clusters.py --retire --confirm`, never
by hand, and `cargo clean` is prohibited because it would take cited evidence under `target/`.

Last cleanup: 2026-10-03 — retired 7 PostgreSQL test clusters through the guarded instrument (`scripts/census_pg_test_clusters.py --retire --confirm`, 399,584,677 bytes: the three failure clusters `PARTICIPATION.2.2`'s live runs retained after their causes were diagnosed and fixed, three older stopped ones and one in the mutation worktree; residue verified, 260 remain; re-census `retirable: 0; kept: 260`, `STRAY: none`). Two in-flight runs, a full live run and a mutation recheck, were left alone by the instrument's own age and state rules. `scripts/census_retained_fixtures.py`: nothing reducible (3 kept whole, cited evidence). Evidence: `target/cleanup_2026-10-03/`. Kept: the demonstration bundles and the build cache (`target/debug`), which is removed only on the director's word.
