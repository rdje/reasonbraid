---
answers:
  - Is everything under target safe to delete?
  - Which disk-note cleanup is authorized for ReasonBraid?
  - Why do independently measured debug subdirectories exceed their parent?
  - What evidence must survive debug-cache retirement?
  - Can the managed mutation worktree be deleted manually?
---
# Disk review retains evidence and shared cache

- Owner: `PEER-COLLAB.4.3.2.2.2.3.37`.
- Preparation: `.37.1`, REASONBRAID-DOC-0310.
- Execution and post-operation qualification: `.37.2`, pending.
- Named original: `59ce6ce0b8eb7244c9709d9aff6c19e9adc0f7b1`.
- Custody: `target/disk_review_2026-10-25/`.
- State: bounded audit/instrument preparation qualified; no retirement yet.

## Authorized inputs and the correction

The director authorized the Desktop disk-notes index and ReasonBraid note as
read-only external inputs. The October 21 audit's project note is 3,662 bytes,
SHA256 b1aaaca0c54ccc1d210bba6f19a2cac027e4c76f3b1eec03a692c6ad47a3bf6a.
The index is 4,637 bytes, SHA256
bd277eea396fb35f593fa6073354d5eb2a4a66872e0af33eb03a34125b78d8e8.
Both byte identities match the saved input_provenance.json receipt.
Only project-relevant evidence is copied into local custody. Other repositories
and the external notes remain read-only; project code never depends on them.

The note's assumption that everything under target is regenerable is false for
this checkout. That directory also contains retained native raw results,
immutable source banks, complete API/book artifacts, intentional failures and
registered worktree data. Ignored status is not a deletion disposition. Blanket
Cargo clean and manual removal of the managed worktree are rejected.

Earlier director instructions accept a cold rebuild when retiring the large
debug cache; SIGNOFF-REPAIR.11.4.3.1.8 and .11 record that authority. A new
rebuild-cost approval is unnecessary. Current evidence still determines the
exact safe subset.

## Current allocations and actual shared inodes

The original sequential census eventually saves a complete report after a tool
dispatcher restart. Its stored child statuses are zero and raw equals JSON;
its outer tool status remains unknown. Preserve it with that limit.

A fresh one-pass native census consumes exit 0. At
2026-10-25T15:49:38Z it attributes 313,133,160 KiB to the project,
310,068,932 KiB to target, 233,731,928 KiB to debug,
156,637,808 KiB to deps and 76,375,092 KiB to incremental.
These are allocated KiB, not sums of file lengths. Its raw native traversal and
actual child wait result are retained. A single traversal counts each hardlink
once; its subtree attribution differs from separately measuring each root.

Native metadata establishes an actual same-device/inode pair across deps and
incremental: device 16777244, inode 175219604, nine links, 3,480 bytes. The exact
two relative paths are in cross_root_hardlink.json and rechecked by the tracked
verify_overlap.py. This disproves the disjoint-roots assumption. It does not
attribute all overlap bytes. The first attempted bounded sample found no pair;
the later successful sample is separately recorded, not retroactively credited
to it. Volume df totals are observations; APFS cloning and unrelated activity
prevent claiming their delta exclusively as this operation's recovery.

## Preserved outputs and bounded selection

The R0752 proof still pins target/debug/reasonbraid-extract: 11,636,456 bytes,
mode 0700, SHA256
fb66d4901b21177d27d1d08ed784a9d56de4dfbb949ca05d4eb855e6c156fc1c.
Current bytes match. Keep it and every top-level debug binary.

An older native diagnosis cites a mapped library still present in deps. Its
exact 3,693,240-byte mode-0700 copy is preserved under
target/disk_review_2026-10-25/retained_diagnostic/, SHA256
06165e4229313de537e72879a304521cf4cd107aedbe4bee0c5c151df036f5e5.
map.json records its historical and retained relative paths. This preserves
that diagnostic input without making a new compiler root-cause claim. Two older
specifically cited deps executables are already absent before this operation.

The first freeze correctly refuses hardlinked incremental data. Its complete
partial gzip, executed producer and traceback remain in freeze_attempt1; the
original outer tool status remains unknown. The whole incremental tree stays.
The real candidate is narrowed to deps only, keeping every hardlinked file and
its ancestors. A single-link removed file cannot alias an incremental inode.

The fresh deps manifest contains 3,076,204 regular-file rows and 2,903,536
retained paths including the root. Its compressed 31,682,811-byte manifest is
SHA256 4ef90d1950cce9d5e166ddb2e6599b7aaa86226642c9e0701b99a647f2d4ff68;
the exact cache producer is SHA256
12fa94f4f6dba9bd24e4a7e54f0f0f689329bc88a45d9180cdf73d8e91c3ce3d.
Fresh full live validation consumes exit 0 with all 3,076,205 entries exact.
Execution revalidates the complete population again before its native guard.

The managed worktree is clean and remains registered/detached at
0720201972e0eecfbc96c62b97ec804e44143949. Its retained PG contexts and cache
have no newly qualified deletion disposition here. The gateway probes, main PG
evidence, release outputs and repository-local dependency stores are retained.

## Qualification and limits

Fourteen real same-volume fixture controls consume exit 0, including actual
removal/retention and independent native find residue; changed/new entries;
mutation after whole-manifest validation; live-user refusal; incremental
hardlinks; symlinks and substituted ancestors; FIFO refusal without reading;
checksum, retention-policy, truncation, extra-row and unsafe-path faults. Prior
control revisions and actual raw outcomes remain separate. No Rust changes,
compiler result, application behavior change or full CI result is claimed.

The checkpoint instrument anchors operations to no-follow directory descriptors,
checks volume/owner/identity, validates the complete frozen population before
any unlink and rechecks each entry immediately before removal. It retains a
synchronized intent, progress and result, then requires exact residue.
Its operation lock is not an interoperable compiler lock. The existing
whole-cache cold-rebuild disposition and an immediately fresh native inactivity
and handle census govern this bounded operation; no concurrent build may start.
This is not the older selective obsolete-session cleanup algorithm or a new
automatic cleaner.

The initial native handle check correctly refuses while this task's own du/gdu
holds debug-directory handles. The predicate is preserved. Named current and
historical evidence, current publication, code, pinned worker, diagnostic copy
and retained debug outputs must match before/after hashes. The protector also
checks sibling identities, clean registered worktree metadata and the unchanged
incremental root. It does not claim a byte hash of every incremental artifact,
unrelated historical file or host database.

Execution .37.2 requires actual native retirement, exact residue/protection,
after-allocation and volume observations, latest cleanup record, book/live sync
and its own normal-hook commit. Full local CI remains mandatory before push.
The repeated dispatcher-completion gap remains owned by P2 .36; neither an
eventually written file nor an absent process invents a lost outer exit.

Tracked instruments and commands:
docs/tasks/artifacts/peer-collab/disk_review_2026_10_25/README.md.
