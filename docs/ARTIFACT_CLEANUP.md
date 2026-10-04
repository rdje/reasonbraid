# Artifact cleanup record

This file holds the date of the last generated-artifact cleanup (startup directive §8). At
startup a session reads the date below; if it is more than 24 hours old, a cleanup is due that
session. Each cleanup overwrites the entry, so only the latest one is kept; earlier entries are
in git history (`git log -p -- docs/ARTIFACT_CLEANUP.md`).

How a cleanup runs, and what it must never touch: `SIGNOFF-REPAIR.11.4.3.1.10`. Retained test
clusters are retired only through `scripts/census_pg_test_clusters.py --retire --confirm`, never
by hand, and `cargo clean` is prohibited because it would take cited evidence under `target/`.

Last cleanup: 2026-10-05 — guarded `scripts/census_pg_test_clusters.py --retire --confirm` removed0 clusters/0 bytes; frozen empty manifest and residue agree268 kept/0 retirable/STRAY none within declared depth2 across main/worktree populations. Retained-fixture census0 reducible/12 cited PG payload fixtures kept whole; nine newer proof-owned clusters directly cited before census. No `.log` in target/release, target/debug/incremental or target/debug/deps;9,675 incremental `.bin` build-cache files (54,225,868,522 bytes) kept. All268 directory/device/runner-receipt hashes, private FIFO metadata (contents unread), publisher3 full pins and APK3 converted-output hashes preserved; prior independent dataset qualification reused, not rerun. No manual artifact/evidence/cache deletion or cargo clean. Evidence: `target/cleanup_2026-10-05/`.
