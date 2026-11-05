# Director-requested safe target cleanup — November 5, 2026

Owner: `PEER-COLLAB.4.4.11.5` / REASONBRAID-CLEANUP-0009.
Fresh custody: `target/cleanup_2026-11-05/`; never rerun completed historical
operations or overwrite earlier receipts. Source: clean bf8e1fa2.

The director requests all safe recovery after reporting inconsistent overall/
target sizes. Measure allocated KiB once across the whole repository so hardlinks
are counted once. Logical file lengths, allocated blocks and observed volume
availability are distinct; do not claim exclusive APFS physical recovery.

The fresh wrapper retains the reviewed no-follow/identity/native-visibility and
full manifest validation/retirement/residue primitives from October25. An exact
cited dylib still exists, and incremental contains hardlinks: the October31
all-or-nothing policy cannot retire those roots wholesale. This selection keeps
all exact cited files/subtrees and ancestors, all hardlinked files/ancestors,
logs and unknown file types. Only single-link unreferenced compiler artifacts
under target/debug/deps and target/debug/incremental may be selected. The roots
stay the same objects; exact retained rows prove the incremental remainder.
Named evidence/code/publication protection is unchanged and recent evidence is
added. Cited files additionally retain their byte hashes. No source, evidence,
worktree, pinned input, global cache or other repository is removed.

Original19 conservative controls remain unchanged. New actual filesystem controls
prove selective cited/subtree/hardlink/log/unknown preservation and uncited cache
retirement;13 applicable original refusal controls also run against the new
planner. A deliberately suppressed citation pin must make the positive control
fail before retirement. Fresh final controls/binding use attempt4; earlier
attempts1/2/3 preserve their baseline/intermediate outcomes and authorize no act.

Run commands through `python3 -B scripts/project_env.py`, retaining separate native
stdout/stderr and exit receipts for each. Use operation.py controls, allocated.py
before_confirm, operation.py freeze, review_manifest.py, operation.py protect-before,
operation.py retire --confirm, operation.py residue, operation.py protect-after,
operation.py qualify, allocated.py after, in dependency order. The operation commands
use `--attempt 4`. Freeze binds HEAD/producers/exact citations. Do not edit tracked
inputs or start a project build until qualification finishes. The native guard
must prove visibility and no active compilers/debug handles immediately before
retirement. All entries validate before the first unlink; no-follow descriptors
recheck each identity at removal. Reconcile an interrupted intent; never retry it
blindly. Public PG retirement remains solely its published guard's responsibility.

Actual outcomes belong in the owning change record. Only qualified exact residue
and unchanged named protection permit declaring the cleanup complete.

Actual operation completed and qualified; see the single change record for
`PEER-COLLAB.4.4.11.5`. Every native action has a sibling `*-native.json` receipt;
`compiler-4/qualified.json`, `residue.json`, before/after protection and
`allocated-comparison.json` are the final evidence. All jobs are consumed. The
native post-allocation census ran concurrently with read-only residue/protection,
after retirement ended; no selected/protected input changed. No actual action
was repeated. Do not rerun this completed namespace.

Citation-pin falsification is reproducible in a disposable fixture by importing
this operation module, setting `cache.OUT = OUT`, temporarily patching
`reference_pins` to return an empty dict, and running
`SelectiveControls.test_actual_selection_preserves_citations_subtrees_and_both_roots_hardlinks`.
Its cited-row assertion must fail before the fixture's retirement call. The raw
run is `selective-red.log`; final controls use attempt4. This fault injection is
not a production command option and never applies to real cache retirement.
