# Artifact cleanup record

This file holds the date of the last generated-artifact cleanup (startup directive §8). At
startup a session reads the date below; if it is more than 24 hours old, a cleanup is due that
session. Each cleanup overwrites the entry, so only the latest one is kept; earlier entries are
in git history (`git log -p -- docs/ARTIFACT_CLEANUP.md`).

How a cleanup runs, and what it must never touch: `SIGNOFF-REPAIR.11.4.3.1.10`. Retained test
clusters are retired only through `scripts/census_pg_test_clusters.py --retire --confirm`, never
by hand, and `cargo clean` is prohibited because it would take cited evidence under `target/`.

Last cleanup: 2026-10-23T06:03:45+02:00 — guarded cleanup removed0 paths/0 bytes; frozen/residue299 clusters agree (256 reduced,43 whole cited), receipt/device/inode/file-count/byte banks exact. Native visibility/inactivity verified, no strays within declared depth2 main/own-worktree reach. Six publisher/guest hashes and FIFO0600 metadata preserved without reading FIFO contents. Independent rg/scandir inventories agree:10,510 compiler-cache .bin components/62,894,028,318 logical bytes retained, no .log in checked cache roots;2,607 top-level logs retained without a qualified standalone-log deletion disposition. No cargo clean, manual cache/cluster/log deletion or foreign-repository writes. Evidence: `target/cleanup_2026-10-23/`.
