# Director disk-note review — October 25, 2026

Owner: `PEER-COLLAB.4.3.2.2.2.3.37`. Named predecessor:
`59ce6ce0b8eb7244c9709d9aff6c19e9adc0f7b1`.
Custody: `target/disk_review_2026-10-25/`.

The authorized Desktop inputs are read-only external evidence. Their recorded
hashes identify the index and project note; no project workflow depends on those
external paths. The project note's blanket target cleanup is unsafe here because
target also contains retained native evidence, immutable source banks and a
registered Git worktree. Do not run blanket Cargo clean or manually delete that
worktree. No other repository may be changed.

The director's earlier cold-build authorization is recorded in
`SIGNOFF-REPAIR.11.4.3.1.8` and `.11`. Current citations narrow the action further.
Keep the pinned extraction worker and every top-level debug binary. The exact
historically mapped diagnostic library has a verified same-volume copy in
`retained_diagnostic/`; its map records the old and retained relative paths.

`cache.py` is a checkpoint-specific instrument. Its production candidate is only
`target/debug/deps`. The first attempted two-root snapshot correctly refused
hardlinked incremental data; the complete partial snapshot, executed source and
raw traceback remain in `freeze_attempt1/`. The entire incremental tree is kept.
All hardlinked deps files and their ancestors are kept too. This operation uses
the accepted whole-cache cold-rebuild disposition, not the old selective-session
compiler lock protocol. Its own operation lock is not a compiler lock. A native
inactivity and handle census must qualify immediately before the operation, and
no concurrent build may start. No automated periodic cache cleaner is added.

The manifest uses no-follow directory descriptors and device/owner/identity
checks. It refuses symlinks, special entries, foreign entries, changed or missing
files and changed retention policy. Full validation precedes any unlink; each
file is rechecked before removal. Roots remain, retained entries must match
exactly, and intent/progress/result/residue receipts are synchronized. An
interrupted retirement must be reconciled from its saved manifest, never blindly
repeated. The command refuses existing proof rather than overwriting it.

Run through the project environment from the repository root:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/disk_review_2026_10_25/controls.py
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/disk_review_2026_10_25/retain_diagnostic.py
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/disk_review_2026_10_25/verify_overlap.py
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/disk_review_2026_10_25/verify.py --self-test
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/disk_review_2026_10_25/run_retirement.py --self-test
```

Controls use exclusive same-volume fixtures and cover actual removal/retention,
changed/new entries, post-validation mutation, live-user refusal, incremental
hardlinks, symlink/ancestor substitution, FIFO refusal without opening it,
checksum/policy/truncation/extra-row faults and unsafe paths. Native `find`
independently checks fixture residue. Earlier control revisions and raw outcomes
are retained separately.

`allocated.py before_confirm` and `allocated.py after` each run one native
`du -xk -d 3 .` traversal, preserving raw output and the actual child's wait status
before the driver finishes. Hardlinks count once within that traversal; separate
roots measured independently cannot be added together. `verify_overlap.py`
rechecks a real cross-root same-device/inode pair; it makes no total overlap-byte
attribution. Report observed volume totals separately: APFS clones and unrelated
volume activity prevent treating their delta as exclusively ours.

After current citations, exact diagnostic copy, controls and manifest qualify:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/disk_review_2026_10_25/protect.py before
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/disk_review_2026_10_25/run_retirement.py
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/disk_review_2026_10_25/cache.py residue
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/disk_review_2026_10_25/protect.py after
```

The protector hashes named adjudication, reference, failed-attempt, preparation
and PG evidence; code/instrument inputs; current publication; and retained debug
outputs outside incremental. It checks the clean registered worktree, all target
sibling identities and the incremental root identity. It does not claim to hash
every incremental cache byte, unrelated historical artifact or host database.
Deleting only single-link deps files cannot unlink an incremental alias.

The dispatcher restart leaves original tool exits unknown. Keep the raw original
census and failed freeze, their recovery records and all native observations.
Fresh complete results must be consumed before publishing a completed cleanup.
Update the latest cleanup entry, canonical decision, live records and book only
after retirement, exact residue and protection qualify; then commit with normal
hooks and verify native handoff. Full local CI is required before any push.

The final read-only `verify.py` joins actual consumed operation receipts with
the complete frozen manifest, independently derives selected logical counts,
requires exact protected snapshots and residue, and compares retained allocated
sizes. It keeps original lost tool exits unknown. Its thirteen copied-fault
controls run on both a synthetic receipt fixture and the eventual actual bundle.
The first synthetic fixture omitted target from the allocation row order; the
unchanged first qualifier missed its positional fault under the actual order.
That red source/raw is preserved. The correction mutates the named retained path
and uses the actual schema, rather than relying on a row position.

After post-operation sizes and all seven actual tool receipts are persisted in
operation_tool_results.json, run:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/disk_review_2026_10_25/verify.py
```

Its qualified.json is a bounded cleanup result. It is not a new application,
compiler, full-CI or exclusive physical-recovery claim.

The first transparent driver failed because it indexed the command array for a
source path after spawning. Its exact source/raw and the first protection snapshot
are retained in retire_attempt1. Native checks find no surviving child, and the
instrument's pre-unlink intent is absent: no deletion occurred. The tracked
run_retirement.py uses a named source path and checks its frozen hash and exclusive
destinations before spawning. Two native child exits (0 and 7) and three
pre-spawn refusals qualify its bounded wait/receipt behavior. It preserves the
child's actual wait status separately from the outer dispatcher result. A fresh
protection snapshot includes the corrected driver before retrying.


The final book uses a fresh `publish_reference.py` composition after standalone
rendering. `make book` intentionally emits a two-file API instruction subtree;
expecting 1,891 files immediately afterward was a diagnostic premise error.
The new producer checks all 521 unchanged runtime inputs and archived API hashes,
holds the established writer lock, copies API assets and publishes the index
last. Independent complete-file graph and four copied-fault checks qualify the
result, with an exact archived current book. It loads parameterized readers only;
no old checkpoint main is rerun and no fresh rustdoc execution is claimed.
Do not run `make book` again after composition without composing a new current
reference under separately owned custody. Native outcome: book1,971/API1,891,
nine libraries,29,867 local file targets valid, four faults rejected/lock released.
Current source49 postcomposition snapshot is separate from the pinned generated
book input. Original native reference generation remains DOC0309.
