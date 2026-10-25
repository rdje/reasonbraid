# Artifact cleanup record

This file holds the date of the last generated-artifact cleanup (startup directive §8). At
startup a session reads the date below; if it is more than 24 hours old, a cleanup is due that
session. Each cleanup overwrites the entry, so only the latest one is kept; earlier entries are
in git history (`git log -p -- docs/ARTIFACT_CLEANUP.md`).

How a cleanup runs, and what it must never touch: `SIGNOFF-REPAIR.11.4.3.1.10`. Retained test
clusters are retired only through `scripts/census_pg_test_clusters.py --retire --confirm`, never
by hand, and `cargo clean` is prohibited because it would take cited evidence under `target/`.

Last cleanup: 2026-10-25T11:27:57.052443+00:00 — guarded sweep removed0 paths/0 bytes;303 retained clusters (256 reduced/47 whole cited) have exact before/after directory/receipt/count/byte banks. Six legacy input hashes and FIFO metadata unchanged without content reads;2472 protected identities/2201 regular-file hashes preserve current adjudication proof and complete prior API/book. Independent rg/scandir inventories agree:10,777 compiler-cache .bin components/63,965,457,302 logical bytes retained, 0 cache logs;2,608 top-level logs retained without a qualified deletion disposition. No strays within declared depth2 main/own-worktree reach. No cargo clean, manual cache/cluster/log deletion or foreign-repository writes. Evidence: `target/cleanup_2026-10-25/`.
