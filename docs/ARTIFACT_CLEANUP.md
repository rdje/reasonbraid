# Artifact cleanup record

This file holds the date of the last generated-artifact cleanup (startup directive §8). At
startup a session reads the date below; if it is more than 24 hours old, a cleanup is due that
session. Each cleanup overwrites the entry, so only the latest one is kept; earlier entries are
in git history (`git log -p -- docs/ARTIFACT_CLEANUP.md`).

How a cleanup runs, and what it must never touch: `SIGNOFF-REPAIR.11.4.3.1.10`. Retained test
clusters are retired only through `scripts/census_pg_test_clusters.py --retire --confirm`, never
by hand, and `cargo clean` is prohibited because it would take cited evidence under `target/`.

Last cleanup: 2026-10-01 — retired 44 PostgreSQL test clusters through the guarded instrument (`scripts/census_pg_test_clusters.py --retire --confirm`, 2,294,363,471 bytes; residue verified: removed set equals the frozen set, 0 left on disk; re-census `retirable: 0; kept: 261`). `scripts/census_retained_fixtures.py`: nothing reducible (5 kept whole). `target/ci-browser/`: nothing to reduce, every run already its receipt except the cited `mac-arm64-0281kcb0`. ⚠️ Not reached by the guard as it stood: 7 retained clusters (441,636 KiB) in the mutation worktree, `target/mutants-wt/target/pg-tests`, below its depth-2 stray scan while it printed `STRAY: none`; not removed by hand. The same day `SIGNOFF-REPAIR.11.77` made the guard read the worktrees and retired them through it, with two clusters from this session's RED runs (9, 558,207,369 bytes). Evidence: `target/cleanup_2026-10-01/`. Kept: the demonstration bundles and the build cache (`target/debug`, its 5,213 incremental `.bin` files included), which is removed only on the director's word.
