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

Last cleanup: 2026-11-24T01:55:01.099044Z — qualified compiler retirement plus11 browser archive/runtime reductions removed44465 file/link entries and4032 empty directories (91820269560 logical bytes); target allocated size fell85.339920GiB,357.294→271.954GiB. Original receipts/logs, cited/hardlinked/unknown files, writable guest state, pinned inputs and the registered worktree remain. Owner: `GENERATED-ARTIFACTS.5.5` (children1/2, CLEANUP0022/0023); recipe: `docs/tasks/artifacts/peer-collab/cleanup_2026_11_24/README.md`; ignored operation receipts: `target/cleanup_2026-11-24/`. Exclusive APFS recovery is not claimed.
