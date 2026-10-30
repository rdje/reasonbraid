# Director-requested target cleanup — October 30, 2026

Owner: `PEER-COLLAB.4.3.3.4.5.1` / REASONBRAID-CLEANUP-0004.
Resume: finish this operation and its normal commit, then guarded services3.4.
Current custody: `target/cleanup_2026-10-30/`; each attempt has fresh exclusive
destinations. Preserve failed attempts rather than overwriting them.

Control reports live in a separate `control-results/` namespace. The first
preparation's outer capture replaced its control report with a wait receipt;
freeze refused before creating a manifest. Keep that failure and use attempt2
after the collision control passes. No real file was deleted by that attempt.

The director requests safe cleanup of the reported target216GB/5105logs. These
are the request's observations, not fresh measurements. This operation imports
the reviewed parameterized readers/guard from
`docs/tasks/artifacts/peer-collab/disk_review_2026_10_25/`; no historical checkpoint
main is rerun. The prior cold-build authorization remains accepted. Candidate
selection is unchanged: `target/debug/deps` only, single-link regular files;
retain all hardlinks/ancestors, the candidate root, the entire incremental tree,
top-level debug outputs, pinned workers, immutable inputs and evidence. No
blanket Cargo clean, registered worktree mutation or other repository write.

The new wrapper binds source hashes, HEAD, custody and current tracked exact
citations. Any existing exact cited deps path refuses the entire operation.
The current citation census and compiler inactivity are preconditions, never
deletion permission derived from age, filename or a copied flag. Filesystem
controls reuse the original real same-volume fixtures; wrapper controls refuse
changed premises and newly present/absent citation bindings.

These commands describe completed attempt2. Existing exclusive output paths
refuse a repeated execution. A future cleanup needs its own task ownership and
fresh custody, rather than a blind rerun of this dated operation. Run from the
repository root through the project environment:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/cleanup_2026_10_30/operation.py controls --attempt 2
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/cleanup_2026_10_30/operation.py freeze --attempt 2
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/cleanup_2026_10_30/review_manifest.py
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/cleanup_2026_10_30/operation.py protect-before --attempt 2
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/cleanup_2026_10_30/operation.py retire --attempt 2 --confirm
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/cleanup_2026_10_30/operation.py residue --attempt 2
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/cleanup_2026_10_30/operation.py protect-after --attempt 2
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/cleanup_2026_10_30/operation.py qualify --attempt 2
```

Keep native output and actual child wait status per action. Native process and
handle visibility requires OS read access. Finish size measurements before the
native retirement guard, and launch no build during the act. Its operation lock
is not a Cargo/compiler lock. The guard validates the full frozen manifest before
unlinking and rechecks every selected entry through no-follow descriptors.
If an operation is interrupted after intent, reconcile saved progress and actual
residue before any retry. `--attempt 2` selects fresh custody; it is not permission
to repeat an unreconciled removal or discard the first attempt.

Protection hashes named prior diagnostics/publication/PG evidence, current mailbox
native evidence, the pinned composite input family, tracked code and retained
debug outputs outside deps/incremental. It checks all target sibling identities,
the incremental root and the clean registered mutation worktree. It does not
claim to hash every incremental cache byte or unrelated artifact. The independent
qualifier joins the frozen selection, actual absence, retained residue and exact
before/after protected snapshots. Logical lengths, single-pass allocated totals
and observed volume availability remain distinct, especially with APFS sharing.

Logs and retained failed fixtures require individual disposition or the public
PostgreSQL retirement guard. A large count alone is no deletion criterion.
Update the latest-only `docs/ARTIFACT_CLEANUP.md` entry and book only after actual
results are consumed. Full product CI and push remain deferred.

Actual result: 33,508 files / 15,331,338,996 logical bytes removed; 3,048,717
retained entries match. Before/after protection agrees on 141,385 identities and
132,196 hashes. Single-pass native allocation observes target226859248→211906900
KiB (216.3→202.1 GiB); seven retained-root totals agree. The larger global volume
availability change is not attributed exclusively to this operation. Exact
receipts, namespace failure, transient unrelated-compiler refusals and frozen
manifest remain in current custody. No project build ran during the act.
