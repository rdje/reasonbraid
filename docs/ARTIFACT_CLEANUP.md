# Artifact cleanup record

This file holds the date of the last generated-artifact cleanup (startup directive §8). At
startup a session reads the date below; if it is more than 24 hours old, a cleanup is due that
session. Each cleanup overwrites the entry, so only the latest one is kept; earlier entries are
in git history (`git log -p -- docs/ARTIFACT_CLEANUP.md`).

How a cleanup runs, and what it must never touch: `SIGNOFF-REPAIR.11.4.3.1.10`. Retained test
clusters are retired only through `scripts/census_pg_test_clusters.py --retire --confirm`, never
by hand, and `cargo clean` is prohibited because it would take cited evidence under `target/`.

Last cleanup: 2026-10-25T16:23:10.029841+00:00 — qualified deps-only retirement removed172669 single-link compiler files/124117564844 logical bytes; exact residue retains2903536 entries. Named evidence/code/publication/worker protection128407 identities/119588 hashes and3856 target siblings/worktree are unchanged. Debug allocated size233731928→112177540 KiB (121554388 KiB decrease); seven retained roots have identical allocated totals. One-pass allocated figures are distinct from logical lengths and exclusive physical recovery; observed available volume space2292000000→2412000000 KiB is not attributed solely to this operation. Whole incremental/shared deps, top binaries, pinned worker, PG/native evidence, release/probes/dependency stores and managed worktree remain. Exact historical mapped-library copy preserved. Actual outer/native child0,13 actual receipt faults refused, prior failure/unknown-exit custody retained. No blanket Cargo clean, manual worktree/cluster retirement or other-repository writes. Evidence: `target/disk_review_2026-10-25/`; tracked protocol: `docs/tasks/artifacts/peer-collab/disk_review_2026_10_25/README.md`.
