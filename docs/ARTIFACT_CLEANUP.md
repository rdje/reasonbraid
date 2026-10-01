# Artifact cleanup record

This file holds the date of the last generated-artifact cleanup (startup directive §8). At
startup a session reads the date below; if it is more than 24 hours old, a cleanup is due that
session. Each cleanup overwrites the entry, so only the latest one is kept; earlier entries are
in git history (`git log -p -- docs/ARTIFACT_CLEANUP.md`).

How a cleanup runs, and what it must never touch: `SIGNOFF-REPAIR.11.4.3.1.10`. Retained test
clusters are retired only through `scripts/census_pg_test_clusters.py --retire --confirm`, never
by hand, and `cargo clean` is prohibited because it would take cited evidence under `target/`.

Last cleanup: 2026-10-02 — retired 10 PostgreSQL test clusters through the guarded instrument (`scripts/census_pg_test_clusters.py --retire --confirm`, 521,809,016 bytes; 9 in the mutation worktree, among them the exit-4 run `PHASE-8.6.4.5.2` left; residue verified: removed set equals the frozen set, 0 left on disk; re-census `retirable: 0; kept: 259`, `STRAY: none`). Waited for the one-hour floor so today's mutation clusters went in the same sweep. `scripts/census_retained_fixtures.py`: nothing reducible (3 kept whole). Evidence: `target/cleanup_2026-10-02/`. Kept: the demonstration bundles and the build cache (`target/debug`, 173,829,392 KiB, its 6,706 incremental `.bin` files included; no `.bin` or `.log` in `target/release` or `target/debug/deps`), which is removed only on the director's word.
