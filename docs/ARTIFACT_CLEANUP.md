# Artifact cleanup record

This file holds the date of the last generated-artifact cleanup (startup directive §8). At
startup a session reads the date below; if it is more than 24 hours old, a cleanup is due that
session. Each cleanup overwrites the entry, so only the latest one is kept; earlier entries are
in git history (`git log -p -- docs/ARTIFACT_CLEANUP.md`).

See `SIGNOFF-REPAIR.11.4.3.1.10` for the cleanup guards. Use
`scripts/census_pg_test_clusters.py --retire --confirm` for guarded whole-cluster
retirement. Use `scripts/census_retained_fixtures.py --population pg --retire --confirm`
for guarded payload reduction that keeps the fixtures and their diagnostics.
Preserve cited evidence under `target/`; `cargo clean` is prohibited.

Qualified compiler-output retirement additionally follows the current owned
procedure at `docs/tasks/artifacts/peer-collab/cleanup_2026_11_05/README.md`.
Future censuses include the launcher-declared intermediate root `target/cargo-build/`
as well as preserved legacy paths; the dated procedure remains a frozen historical
operation, not authority to delete a new population.

Last cleanup: 2026-12-07T10:35:56Z — removed 58,340 reproducible Rust compiler files and 389 empty directories, with exact residue and protected files verified. Across both December 7 passes, `target/` occupied 61.90 GB less allocated space. Owner `GENERATED-ARTIFACTS.5.8.7`.
