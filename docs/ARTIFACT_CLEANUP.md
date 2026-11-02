# Artifact cleanup record

This file holds the date of the last generated-artifact cleanup (startup directive §8). At
startup a session reads the date below; if it is more than 24 hours old, a cleanup is due that
session. Each cleanup overwrites the entry, so only the latest one is kept; earlier entries are
in git history (`git log -p -- docs/ARTIFACT_CLEANUP.md`).

How a cleanup runs, and what it must never touch: `SIGNOFF-REPAIR.11.4.3.1.10`. Retained test
clusters are retired only through `scripts/census_pg_test_clusters.py --retire --confirm`, never
by hand, and `cargo clean` is prohibited because it would take cited evidence under `target/`.

Qualified compiler-output retirement additionally follows the current owned
procedure at `docs/tasks/artifacts/peer-collab/cleanup_2026_10_31/README.md`.

Last cleanup: 2026-11-02T16:35:41.865955+00:00 — read-only guarded review: removed0 paths/0bytes, PG retirable0/kept375, scoped stray verdict none. Main-checkout required Rust roots list11,558 incremental .bin entries; top-level2,609 logs/1.bin; all retained with cited diagnostics, current archive/input pins and compiler caches. Evidence: `target/cleanup_2026-11-02/`; procedure: `docs/tasks/artifacts/peer-collab/cleanup_2026_11_02/README.md`; owner `PEER-COLLAB.4.4.11.3`.
