# Artifact cleanup record

This file holds the date of the last generated-artifact cleanup (startup directive §8). At
startup a session reads the date below; if it is more than 24 hours old, a cleanup is due that
session. Each cleanup overwrites the entry, so only the latest one is kept; earlier entries are
in git history (`git log -p -- docs/ARTIFACT_CLEANUP.md`).

How a cleanup runs, and what it must never touch: `SIGNOFF-REPAIR.11.4.3.1.10`. Retained test
clusters are retired only through `scripts/census_pg_test_clusters.py --retire --confirm`, never
by hand, and `cargo clean` is prohibited because it would take cited evidence under `target/`.

Qualified compiler-output retirement additionally follows the current owned
procedure at `docs/tasks/artifacts/peer-collab/cleanup_2026_11_05/README.md`.
Future censuses include the launcher-declared intermediate root `target/cargo-build/`
as well as preserved legacy paths; the dated procedure remains a frozen historical
operation, not authority to delete a new population.

Last cleanup: 2026-11-13T00:16:58Z — daily safe review retained386 PG and40 browser/console fixtures with0 retirable/reducible payload; all six required legacy/current Rust roots and top-level bin/log listings reviewed, removed0 paths/0 bytes. Owner: `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.16.15`; procedure/receipts: `docs/tasks/artifacts/peer-collab/cleanup_2026_11_13/README.md` and `target/cleanup_2026-11-13/review-7un695pr/`.
