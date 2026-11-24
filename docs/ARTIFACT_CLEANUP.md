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

Last cleanup: 2026-11-24T01:01:22.880001Z — qualified compiler-only retirement removed40593 files/402 empty directories (85586574763 logical bytes); target allocated size fell79.521584GiB, with cited/hardlinked/unknown files, logs and protected hashes retained. Owner: `GENERATED-ARTIFACTS.5.5.1` / `REASONBRAID-CLEANUP-0022`; recipe: `docs/tasks/artifacts/peer-collab/cleanup_2026_11_24/README.md`; ignored operation: `target/cleanup_2026-11-24/compiler-sweep/compiler-3/`. Remaining fixture review is child2; exclusive APFS recovery is not claimed.
