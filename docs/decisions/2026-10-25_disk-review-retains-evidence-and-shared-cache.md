---
answers:
  - Is everything under target safe to delete?
  - Which disk-note cleanup is authorized for ReasonBraid?
  - Why do independently measured debug subdirectories exceed their parent?
  - What evidence must survive debug-cache retirement?
  - Can the managed mutation worktree be deleted manually?
  - How are cleanup child status and exact retained evidence verified?
  - Why is checkpoint parity scheduled before the next push?
---
# Disk review retains evidence and shared cache

- Owner: `PEER-COLLAB.4.3.2.2.2.3.37`.
- Preparation: `.37.1`, REASONBRAID-DOC-0310.
- Execution and post-operation qualification: `.37.2`, REASONBRAID-DOC-0311.
- Named original: `59ce6ce0b8eb7244c9709d9aff6c19e9adc0f7b1`.
- Custody: `target/disk_review_2026-10-25/`.
- State: bounded retirement, exact residue/protection and allocations qualified.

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


## DOC0311 actual operation and final qualification

The corrected tracked driver and native cleanup child consume exit 0. All
3,076,205 frozen entries validate before the first unlink. At
2026-10-25T16:21:23.265637Z native visibility is positive and the compiler/debug
handle populations are empty. The synchronized intent precedes removal.
At 16:23:10.029841Z the operation finishes: 172,669 files, zero directories,
124,117,564,844 logical bytes removed; 2,903,536 manifest entries retained.

Fresh live residue consumes exit 0 and verifies every retained identity and all
selected paths absent. Named protection before/after is exact: 128,407 identities,
119,588 regular-file hashes, 3,856 sibling roots and unchanged clean registered
worktree metadata. The diagnostic copy and actual shared-inode pair remain exact.
Both positively observed driver/child identities are absent; retained rb --help
consumes exit 0. No new compiler/application test result is inferred.

The final one-pass allocation child and outer command consume exit 0. At
2026-10-25T16:41:27Z the project reports 191,717,380 KiB and target 188,695,956 KiB.
Debug falls from 233,731,928 to 112,177,540 KiB; its attributed deps portion falls
from 156,637,808 to 35,083,420 KiB. Both differences are 121,554,388 KiB
(115.9 GiB rounded). All seven separately named retained roots have unchanged
allocated totals, including whole incremental and the managed mutation worktree.
These dated allocated observations are not an exclusive physical-recovery claim.

Available volume space is observed at 2,292,000,000 then 2,412,000,000 KiB.
The invoked GNU df's used figure is capacity minus free; a fresh statvfs check
re-derives its current counters exactly. Native df and statvfs agree on current
available space. The installed native df manual explains shared APFS virtual
volumes: capacity/free pool and per-volume used figures have different bases.
Do not mix the native used column with GNU's derived pool-used figure or assign
all observed free-space change to this cleanup. Both installed manuals and
native oracle outputs are retained in custody; these are read-only required
OS/tool reference inputs, with no system or other-repository modification.

Final verify.py consumes exit 0, independently derives the removal counts from
the complete frozen manifest, joins all seven consumed native operation receipts,
requires exact protection/residue/retained allocation and preserves both original
lost outer exits as null. All thirteen actual copied receipt faults are rejected;
the earlier synthetic positive and thirteen refusals remain separately scoped.

Two local instrumentation mistakes were repaired before the final operation.
The first qualifier's positional mutation missed a fault under the actual
allocation row order; the actual-order baseline fails and the named-path repair
passes. The first transparent wrapper indexed retire as its source path after
spawning and exits 1. Native checks find no surviving cleanup child, no intent
and no deletion. Its executed source/raw and first protection snapshot are
preserved in retire_attempt1. The corrected tracked run_retirement.py validates
the named source before spawning: native exits 0/7 are recorded exactly and
missing source, wrong hash and existing output all refuse before child launch.
The final pre-operation protection includes that corrected driver and reader.

The latest-only cleanup record and book now state the actual result. Original
unknown tool exits, failed freezes/drivers, immutable prior raw/source banks,
all PG/native/reference evidence and the exact diagnostic copy remain retained.
The cache is colder by the director's accepted disposition; no performance,
full-CI, provider, public serving or release qualification follows.

## Due checkpoint currency is separately owned

While recovering the due pre-push workflow, the unchanged public checkpoint list
still ends with make book, whereas the qualified documentation CI migration runs
cargo xtask docs and publishes the complete reference. Its PG command also omits
CI's required pinned-browser launcher; the browser contract explicitly leaves
controls unqualified without R3_BROWSER_BIN, absent in this observation. This is
source/list evidence, not a count of skipped outcomes from a historical run.

P1 PEER-COLLAB.4.3.2.2.2.3.38 owns baseline, bounded parity repair, actual complete
local CI, then the due push and consumed remote jobs, with a commit per child.
No repair or heavy new CI starts during dirty cleanup. Profile20.7 follows that
checkpoint. The generic dispatcher-completion issue remains P2 .36; the bounded
wait driver does not claim to close it. All fourteen macro statuses stay unchanged.


## Current complete reference after the narrative rebuild

A post-book diagnostic initially expected all 1,891 API files after make book
and fails. The actual dispatcher and documented standalone contract explain the
result: make book intentionally replaces the API subtree with two instruction
files. The cleanup protection snapshot already contained those two files; its
before/after equality does not establish a complete reference. No cache-loss
finding follows from that diagnostic. Its raw result remains preserved.

The fresh tracked publish_reference.py instead composes the updated narrative
with the unchanged complete DOC0309 API, using the established writer lock,
source checks and index-last publication procedure. No old checkpoint main is
rerun. It matches all 521 runtime inputs to the sealed reference bank and every
archived API byte to the cleanup protection hashes before copying. A postcompose
snapshot separately records all 49 current publication sources; the composition's
actual generated-book input bytes have their own prior manifest.

Native composition consumes exit 0. The complete 1,971-file book includes all
1,891 unchanged API files and nine library roots; 29,867 local href/src file
targets resolve. Missing/changed API, escaping book link and wrong source bank
copies all refuse. The ordinary reference checker consumes 0 before and after
publishing the API index. The archived API and runtime sources remain exact,
the final complete book has an independently checked archived copy, and the
writer lock is released. This is current-book composition with previously
qualified Rustdoc, not fresh rustdoc, fragment/browser, SDK or remote execution.

DOC0311 also corrects the preparation's label for job67510: it was the source
shape census, not a rendered-anchor check. The original actual make book did
pass; no other result is substituted for it. Current synchronized make book
and the actual build_book_pages.py --renderer check consume 0, the latter
confirming 701 headings and zero missing rendered anchors. The complete API
composition follows those standalone render checks, keeping the same narrative.
