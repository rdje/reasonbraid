# Daily read-only artifact review — November 6, 2026

Owner: `PEER-COLLAB.4.4.11.7` / REASONBRAID-CLEANUP-0011.
Starting revision: `8fbacd6a`; only this maintenance's documentation is changed.
Fresh custody: `target/cleanup_2026-11-06/`. Never reuse this namespace.

From the repository root, with native read-only OS process visibility:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/cleanup_2026_11_06/review.py
```

The tracked driver invokes the published PostgreSQL and browser/console fixture
censuses without retirement flags. It records actual child statuses, full stdout
and stderr, byte lengths and hashes. NUL-delimited listings cover required legacy
Rust roots, launcher-declared `target/cargo-build` roots and root-level bin/log
artifacts. Missing optional directories are explicit in `roots.json`. Existing
roots must be real directories on the repository volume; ripgrep does not follow
child symlinks. Lists describe names, not obsolescence or payload integrity.

All artifacts are retained. An eligible public census row needs its own exact
guarded disposal plan before removal. No historical operation is replayed, and
no compiler clean, manual cluster deletion or other-repository write occurs.
Read-only native OS process inspection and the installed toolchain are necessary
external dependencies; all generated project output remains on this volume.

Policy-source comparison: claim-verification copies are byte-identical; README
neutral bodies agree, with only local adoption notes differing. The containment
guide hash matches the canonical September21 adoption record. No policy change
is required. Actual review results belong in the owning leaf's change record.
