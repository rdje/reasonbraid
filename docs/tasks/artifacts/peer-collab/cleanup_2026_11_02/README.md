# Daily read-only artifact review — November 2, 2026

Owner: `PEER-COLLAB.4.4.11.3` / REASONBRAID-CLEANUP-0007.
Source revision: `03df4e565accd414e1d88b6b279f07ba42b44daf` (R1195).
Custody: `target/cleanup_2026-11-02/`. Actual results and limits belong to the
owning change record. These are historical output destinations: future reviews
need new ownership and fresh custody, never overwrite this evidence.

The main checkout's target/release, target/debug/incremental and target/debug/deps
roots and their target/debug ancestors were checked as real directories on the
repository device before listing. Ripgrep does not follow child symlinks. The
listing measures names, not cache obsolescence, payload integrity or safe removal.
All entries are retained. The public PostgreSQL census is read-only and uses
native OS process visibility, the necessary read-only external dependency.
All project-owned output remains on the repository volume.

Actual commands, from the repository root:

```bash
python3 -B scripts/project_env.py python3 -B scripts/census_pg_test_clusters.py > target/cleanup_2026-11-02/clusters-dry.log 2>&1
python3 -B scripts/project_env.py rg --files --hidden --no-ignore -0 -g '*.bin' -g '*.log' target/release target/debug/incremental target/debug/deps > target/cleanup_2026-11-02/cache-paths.nul
python3 -B scripts/project_env.py rg --files --hidden --no-ignore --max-depth 1 -0 -g '*.bin' -g '*.log' . target > target/cleanup_2026-11-02/top-level-paths.nul
bash scripts/check_no_background_jobs.sh > target/cleanup_2026-11-02/handoff-before-book.log 2>&1
```

Each native command returns0. NUL-delimited lists preserve whole path names.
`review-receipts.json` records actual command statuses, scopes and the inspected
counts. The public guard reports zero retirable/375 kept clusters across the
main checkout and its one registered worktree population. Its stray verdict is
limited to the printed depth2 scan bases, not every directory on the volume.
With no eligible retirement, no retirement/deletion command was run. No compiler
retirement, Cargo clean, manual PG removal, submodule or other-repository write
is part of this review. A suffix, age or path count grants no disposal authority.

The normal commit includes current task/live/book records. A final native
handoff check after the commit must also print `handoff: OK`. The current
session needs a clean health exit; the director's PNT continuation remains
valid. A fresh session starts the complete clean checkpoint owned by
PEER-COLLAB.4.4.13.2.2.2.2.2, then authorized publication and actual remote CI13.3.
No full-checkpoint pass or push is claimed by this maintenance review.
