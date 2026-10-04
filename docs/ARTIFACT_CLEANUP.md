# Artifact cleanup record

This file holds the date of the last generated-artifact cleanup (startup directive §8). At
startup a session reads the date below; if it is more than 24 hours old, a cleanup is due that
session. Each cleanup overwrites the entry, so only the latest one is kept; earlier entries are
in git history (`git log -p -- docs/ARTIFACT_CLEANUP.md`).

How a cleanup runs, and what it must never touch: `SIGNOFF-REPAIR.11.4.3.1.10`. Retained test
clusters are retired only through `scripts/census_pg_test_clusters.py --retire --confirm`, never
by hand, and `cargo clean` is prohibited because it would take cited evidence under `target/`.

Last cleanup: 2026-10-04 — retired 1 stopped, uncited project test cluster through `scripts/census_pg_test_clusters.py --retire --confirm` (52,665,224 logical bytes; removed set equals frozen manifest, path absent, residue verified:259 kept/0 retirable/STRAY none within declared depth2 across main/worktree populations). Retained-fixture census:0 reducible/3 cited payload fixtures kept whole. No `.log` in target/release, target/debug/incremental or target/debug/deps; 9,112 incremental `.bin` build-cache files kept. Publisher pins and strict APK producer/datasets reverified unchanged; no manual artifact/evidence/cache deletion or cargo clean. Evidence: `target/cleanup_2026-10-04/`.
