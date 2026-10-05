# Artifact cleanup record

This file holds the date of the last generated-artifact cleanup (startup directive §8). At
startup a session reads the date below; if it is more than 24 hours old, a cleanup is due that
session. Each cleanup overwrites the entry, so only the latest one is kept; earlier entries are
in git history (`git log -p -- docs/ARTIFACT_CLEANUP.md`).

How a cleanup runs, and what it must never touch: `SIGNOFF-REPAIR.11.4.3.1.10`. Retained test
clusters are retired only through `scripts/census_pg_test_clusters.py --retire --confirm`, never
by hand, and `cargo clean` is prohibited because it would take cited evidence under `target/`.

Last cleanup: 2026-10-06T01:23:13+02:00 — guarded cluster cleanup removed0/0 bytes; frozen/residue agree281 retained directories with exact device/inode/receipt/file-count/byte banks,0 retirable and no strays within declared depth2 main/own-worktree reach. Fixture census0 reducible/25 PG payloads kept whole; previously uncited pretest cluster protected by direct tracked citation before act. All10 protected paths, publisher3/guest3 hashes and private FIFO0600 metadata preserved without reading FIFO contents; prior independent dataset qualification reused. No checked .log files; 9,717 incremental .bin build-cache files (54,628,426,890 bytes) retained, independent rg/walk populations agree. No manual evidence/cache deletion or cargo clean. Evidence: `target/cleanup_2026-10-06/`.
