# Artifact cleanup record

This file holds the date of the last generated-artifact cleanup (startup directive §8). At
startup a session reads the date below; if it is more than 24 hours old, a cleanup is due that
session. Each cleanup overwrites the entry, so only the latest one is kept; earlier entries are
in git history (`git log -p -- docs/ARTIFACT_CLEANUP.md`).

How a cleanup runs, and what it must never touch: `SIGNOFF-REPAIR.11.4.3.1.10`. Retained test
clusters are retired only through `scripts/census_pg_test_clusters.py --retire --confirm`, never
by hand, and `cargo clean` is prohibited because it would take cited evidence under `target/`.

Last cleanup: 2026-10-26T16:29:21.913841+00:00 — guarded sweep removed 0 clusters/bytes; all 304 retained directory identities verified. Named Rust roots checked: 10,044 incremental cache bins kept, no release/deps bins or logs; 2,610 top-level log/bin candidates kept without a qualified individual deletion rule. No evidence/cache/other-repository deletion. Evidence: `target/cleanup_2026-10-26/`.
