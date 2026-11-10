# Recent changes and documentation

## In short

Recent implementation changes, their actual checks and their remaining
limits appear here directly from the work records. Extended explanation
may follow in a named documentation task; existing behavior descriptions
must already be accurate. Product qualification is reported separately in
[Roadmap and progress](roadmap.md) and the
[qualification review](qualification-review.md).

<!-- derived by scripts/build_change_views.py; edit the owning task leaf -->

Twenty recent dated records and every pending documentation record are
shown. Earlier records remain in their named task trees and Git history.

## 2026-11-10 — Retain and recheck the original mailbox operator profile source

`REASONBRAID-REPAIR-1307` · `PEER-COLLAB.4.4.6.2.3.3.1` · source: `docs/tasks/PEER-COLLAB.md`

GuestMailboxProfile::hold_file returns a non-cloneable held file owner with immutable profile DATA and repeatable check_source. Shared protected configuration loading retains exact root/file/name/metadata/bytes and rereads them; snapshot read/load_file still return DATA and do not retain custody.

**Limits:** filesystem source custody only, no original mailbox host/Call, referenced runtime/provider/certificate/artifact/credential, current admission, producer, deadline renewal or accounting/release permission. Actual startup, Call/request and focused composition remain2/3/4; broad feature/full/native and publication qualification stay separately owned. No new full CI pass.

**Documentation:** current

- [x] **REPRODUCE / ISSUE** — source review at clean2020d697: profile load_file calls configuration_file::read and retains only parsed Data. No repeatable file identity/custody exists after return. Existing protected snapshot control intentionally keeps its old DATA after the named file changes. Parent leaf decomposed before source edits; original host3.2.4 coordinated, no task/root conversion. README/roadmap14.3/14.6/17.4, relevant Knowledge Map/canonical source/preparation contracts and book profile/source/host sections reviewed.
- [x] **ROOT CAUSE (WHY + WHERE)** — configuration_file::read formerly discarded its root/file descriptors after the one protected read; profile load_file parsed those bytes. Reopening a valid equal-byte replacement yields equal DATA, which cannot establish original file custody. Reuse that shared reader as private HeldConfiguration rather than duplicating filesystem protection.
- [x] **FIX** — retain original descriptors, relative name, finite bound, stamp and bytes. check verifies held metadata, rereads exact bytes and rediscovered protected root/name/parents; same-byte replacement, links, changes and nested repositories refuse. Public HeldGuestMailboxProfile owns it, exposes only DATA/check_source and fixed diagnostics; no Clone/serde/descriptor escape. Unsupported platforms continue to refuse protected filesystem loading.
- [x] **ADDRESSED / FOCUSED CHECK** — CARGO_BUILD_JOBS=1 project_env cargo test -p reasonbraid-node --lib --locked guest_mailbox::profile::tests -- --test-threads=1 exits0:5 passed/0 failed. Two new actual-file controls cover repeated original reads, exact8192 boundary/overrun, same-byte replacement distinguished from valid fresh snapshot, same-inode same-length edits, permissions/hardlinks/symlinks, replaced/untrusted parents, nested Git marker and missing source. Profile DATA remains unchanged after source refusal. Log: target/mailbox-profile-hold_2026-11-10/profile-tests.log.
- [x] **NO REGRESSION** — selected existing mailbox_policy::tests::files control exits0:1 passed/0 failed after compiling current shared-reader source. Actual snapshot loading/protected paths, permissions/links/FIFO/ACL safeguards stay exercised. Log: target/mailbox-profile-hold_2026-11-10/policy-file-tests.log. cargo fmt -p reasonbraid-node -- --check, git diff --check and book links exit0. One own build worker; native vm_stat/memory_pressure sampled before and during compilation with sufficient headroom, no swap or high-memory stop.
- [x] **LOCKSTEP** — book documents the held/snapshot API distinction and example, exact checks and remaining original host/startup/Call/producer limits. Task decomposition/next leaf, index and overwritten pointer align. Generated book views and normal hooks run before clean per-leaf commit; no broad suite or native VM repeated between implementation slices. No source qualification inherited from published521c9c30; next full/push owners remain unchanged. First normal commit attempt correctly refuses GUEST-ACTION-PREMISES on the five changed Rust inputs. Explicit scoped diff review covers the shared held file primitive, mailbox profile wrapper/tests and two export/doc facades; no new runtime selector, native launch, source import graph or budget path. Update only those five hashes; unchanged checker exits0 on its original inventory. This is static drift acknowledgement, no renewed action/runtime qualification. The normal commit is retried with every hook still enabled.

## 2026-11-10 — Complete due safe artifact review

`REASONBRAID-CLEANUP-0013` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.16.12` · source: `docs/tasks/PEER-COLLAB.md`

repeated the tracked daily review with fresh same-volume custody; all generated evidence retained because no payload was proven safe to remove.

**Limits:** scoped read-only maintenance, no full-volume or payload-integrity audit, compiler retirement, runtime qualification or source publication.

**Documentation:** current

- [x] **ISSUE / OWNERSHIP** — startup8 review due at clean10e7a833; latest cleanup2026-11-08T00:03:51Z. Leaf owned before census/output changes. README policy neutral body and claim policy match authorized donors; containment guide SHA2568f77fa39c9bcb9cfc43166259a627a6ced64682030088400b727dccc5d674a53 matches prior local adoption. Other repositories were read-only.
- [x] **FIX / VERIFIED** — existing November6 review.py driver run through project_env with only a fresh output binding. Native process visibility is required: sandbox attempt refused ps before census; native rerun exits0. Four actual command receipts exit0/empty stderr; all output lengths/SHA256 rechecked. Public PG census:386 kept/0 retirable, no stray within printed depth2 bases. Browser/console:40 retained/0 reducible. Cache listing2274 paths and top-level listing2610 paths reviewed as names, not deletion authority.
- [x] **NO REGRESSION** — removed0 paths/0 bytes; no retirement flag, cargo clean, manual PG deletion, FIFO reads or submodule implementation/pin changes. Present legacy/current roots and absent current release recorded explicitly. Fresh custody: target/cleanup_2026-11-10/review-i47hqgbz/capture/. The earlier failed ps attempt is not census evidence. Published/full feature gates stay separately owned; formatting or these readbacks prove no runtime behavior.
- [x] **LOCKSTEP** — latest cleanup record overwritten, book periodic review current, pointer records director resume and original next source-binding leaf. Derived book views and focused book links pass; normal mandatory hook checks remain enabled. Empty untracked brief/clean commit before next slice.

## 2026-11-08 — Restore actual task-tree parents while preserving maintenance evidence

`REASONBRAID-REPAIR-1306` · `PEER-COLLAB.4.4.12` · source: `docs/tasks/PEER-COLLAB.md`

move the intact maintenance34–42 block under its declared existing parent PEER-COLLAB.4.3.2.2.2.3 instead of proposed5. Restore one earlier task header's lost30-space indentation so the destination branch is structurally intact. Declared IDs, statuses, goals, evidence and runtime behavior unchanged; only this work unit's lifecycle/frontier advances outside the repaired block.

**Limits:** scoped structural history/Markdown repair, not historical code audit, new general parentage gate, task-status reclassification, runtime activation or source/producer qualification. Existing book search-size P2 remains owned. Published source and native/production/terminal/full-CI limits unchanged.

**Documentation:** current

- [x] **ISSUE / OWNERSHIP** — R1190 witness pins maintenance34 actual parent5 versus declared3. Current audit extends the exact affected contiguous block through42,20 definitions. Task12/R1306 owns the move before edits. Destination audit additionally finds a real unfenced root-level task header prematurely ending the expected parent. Log/own this P1 blocker here before immediate fix.
- [x] **ROOT CAUSE / RELEVANT HISTORY** — audit all14 commits changing definition lines for this block with before/after parent snapshots and complete patches. Every top sibling was introduced already under5; no IDs were removed. Nine introductions:34=5ee04ff3,35=42f4523c,36=6aabf3f3,37=59ce6ce0,38=b7709ada, 39=5f1ab812,40=bb54f1c9,41=261b20de,42=d6a2d8c2. Structural extensions: 68523115 adds37.1/.2;93b36724 adds38.3.1/.5;1d1bf129 adds38.6;996f84c1 adds38.7;1174eeed adds38.8. This reviews structural introduction/extension, not unrelated implementation history, whose code and evidence are unchanged.
- [x] **DESTINATION ROOT CAUSE / FIX** — canonical leaf reader confirms existing .4.3.2.2.2.3.3.3.2.3.3.2.2.2.4 is a real list node, not a fenced example. 6bce79cb introduces its header with30 spaces;1be30824 strips them while its fields stay indented32. Restore that one header to30; actual parent changes from None to its declared immediate parent. Compute destination boundary only afterward; next proper sibling is .4.3.2.2.2.4, not the malformed deep node.
- [x] **ADDRESSED** — move original block intact before that proper sibling; no reindent/content/status rewrite inside it. All20 physical parents correct, both ordinary destination and adjacent/proposed branch parents correct. Full moved bytes/hash and all main IDs/status snapshots agree. Source-level next work remains original Node source binding, no ownership minted by labels.
- [x] **NO REGRESSION / REVIEW** — unchanged438 derived records after operation, normal source-book derivation and diff checks pass. Complete linked renderer succeeds, including R1305 native result/publication correction and all9 library references. First resource admissions launch no child; final warm unchanged-source2GiB forecast/4.5GiB minimum leaves expected2.5GiB host margin, actually admitted above7GiB/normal pressure. Native command completes0/reaps, no memory stop; known search warning retained rather than suppressed.
- [x] **LOCKSTEP** — original roadmap scope/IDs/evidence remain, physical hierarchy and current index/pointer now agree. Record completed repair once, derive review, normal hooks/commit/brief0 before original source-file/Call/ profile binding2.3.3 coordinated with host3.2.4. No push or full CI here.

## 2026-11-08 — Verify complete original opaque mailbox carrier and joined cleanup under unchanged guards

`REASONBRAID-REPAIR-1305` · `PEER-COLLAB.4.4.6.2.3.2.2.2.2.2.2.2.2.2.2.2.3.3` · source: `docs/tasks/PEER-COLLAB.md`

repaired firmware-v2 carrier now passes the required actual full diagnostic: original413136 input/13parts, exact guest hash/provider final user, full escaped65536-byte answer and all actual Child/thread/socket/FD cleanup. This closes the physical carrier repeat, not original Node/source/Call binding, production mailbox launch, private completion, accounting or full feature9.

**Limits:** synthetic local source/TLS fixture, one call/model/auth and original diagnostic owners. Provider response1181558 bytes is within dedicated2MiB bridge, not generic256KiB permission. No real provider, host confinement, private kernel/QEMU cause, current Node permission, terminal/usage proof or full CI/remote/complete feature qualification. Earlier single-file failure stays historical; no causal performance comparison across these runs claimed.

**Documentation:** current

- [x] **ISSUE / OWNERSHIP** — R1189 full single-file case hits CPU guard while smaller input carries the full answer; R1190 bounded manifest/parts repair and actual new archive remain physically unverified. Active child3 owns public full repeat and exposed repairs before launch. Fresh three samples6.1038GiB admit calibrated3.5GiB forecast; earlier refused admissions remain retained.
- [x] **ROOT CAUSE / ADDRESSED** — actual current fixed full probe reaches firmware-v2 manifest and all13 parts, guest exact length/hash, CLI completion and source request. All native full-case acceptance predicates true under original runtime guards. Required carrier correctness is now observed rather than inferred from file/source controls, a smaller sample or archive labels.
- [x] **INDEPENDENT DATA CHECKS** — independently concatenate all13 retained parts and compare byte-for-byte to413136-byte input/pinned hash. Parse actual retained provider JSON, take final user input_text, compare complete UTF8 bytes to original. Independently read answer.raw: exactly65536 bytes all0x01, expected digest. Raw stdout/stderr extents match report. Final artifact/input names/pins reverified by original owner; returned report remains DATA only.
- [x] **NO REGRESSION / CUSTODY** — original input unchanged,20 preparation FDs/4boot/3directory handles close,3inheritedFD scope retained; all source/ fixture threads and sockets consumed. Actual direct Child0/reap/group/output/ finalCPU and private causes0 consumed. Native no-background census exits0, handoff: OK. Host observations do not claim continuous whole-job peak RAM; actual native resource monitor retains its514 samples and old finite guards.
- [x] **EXPOSED DOCUMENTATION DEFECT** — affected messages section still calls firmware-v2 unrun and presents earlier7e64a44f remote failures as current. Source-read and R1283/R1287 canonical records establish exact clean131d9f6f local and published521c9c30 remote qualification. Correct current narrative while keeping original failures/one-time exception/P1 causes historical and later-source full/remote limits. No new CI claim or remote run is invented.
- [x] **LOCKSTEP** — book documents actual full diagnostic evidence/limitations; current publication paragraph reconciled to canonical receipts. Live status adds scoped local physical result without changing Mostly Done or production gates. Tree/index/MEMORY advance to scheduled placement12 (read-ahead34–42, complete relevant history still required), then original source binding. Derive pages, normal commit/hooks/brief0 before task switch; no push now.

## 2026-11-08 — Calibrate native VM admission from retained observations without changing runtime guards

`REASONBRAID-REPAIR-1304` · `PEER-COLLAB.4.4.6.2.3.2.2.2.2.2.2.2.2.2.2.2.3.2` · source: `docs/tasks/PEER-COLLAB.md`

refine whole-job expected memory from5GiB to3.5GiB using fixed2GiB guest configuration and retained comparable native VM observed footprints. Minimum host availability6GiB leaves expected2.5GiB headroom. This is an admission forecast, not a new runtime limit, hard cap or peak-memory claim. Actual full opaque probe goal/acceptance carries unchanged into child3.

**Limits:** no actual full firmware-v2 execution, input/provider/answer comparison, cleanup qualification, Node/source/producer/terminal or full CI/remote result. Earlier extra reserved-window request is superseded by calibrated forecast; no project input is needed. Fresh host headroom still controls actual launch.

**Documentation:** current

- [x] **ISSUE / OWNERSHIP** — initial5GiB forecast unnecessarily required7.5GiB availability. Active native leaf owned resource review before updates. Actual headroom fell further during review; recalibration does not manufacture room or make an unlaunched probe successful. Parent physical proof stays open3.
- [x] **ROOT CAUSE / FIX** — inspect own public fixed runtime arguments and retained actual native footprint observations before refining forecast. Allow 3.5GiB for the job, including substantial margin above about2GiB observed VM footprint, and require6GiB free/normal pressure/start below80% used. Original monitored3GiB footprint guard is not reclassified as a hard containment cap.
- [x] **ADDRESSED (admission only)** — updated exact native admission reads current memory and refuses at4.7GiB before start. No guest/probe test ran. Save observations/basis, carry exact physical goal and acceptance to child3, commit completed calibration before final resource recheck.
- [x] **NO REGRESSION** — no source/clock/root/VM/guard change, no old artifact relabeled. Earlier local lifecycle/Core/CLI/compatibility/ZIP and linked9-library docs remain committed/passing; full native/source gates remain. No own job is driving the unavailable headroom; interventions never target other projects.
- [x] **LOCKSTEP** — tree/index/MEMORY use calibrated6GiB condition and active actual-repeat child3. Derive review, normal hooks/commit/brief0, recheck once more, native census if a resource handoff is necessary. No new confirmation question or publication, and no physical qualification from this record.

## 2026-11-08 — Preserve native mailbox readiness checkpoint at the actual RAM blocker

`REASONBRAID-REPAIR-1303` · `PEER-COLLAB.4.4.6.2.3.2.2.2.2.2.2.2.2.2.2.2.3.1` · source: `docs/tasks/PEER-COLLAB.md`

all previously deferred local lifecycle/Core/CLI/old-writer/old-Node/ ZIP/linked-doc work is committed and verified in R1299–1302. Next full mailbox physical check remains unexecuted: native admission refuses before launching any VM. Actual full proof stays active in child2, not closed by readiness.

**Limits:** no new physical qualification, runtime failure, benchmark, source/ Node/producer/terminal permission or complete feature/full CI pass. All old required native gates stay. Completed source/tests are not held uncommitted. Placement12 preparatory review only; actual move and complete history audit remain after native repeat as already scheduled.

**Documentation:** current

- [x] **ISSUE / OWNERSHIP** — original active native-repeat leaf owned before admission or source changes. Concrete host headroom prevents safe launch at the planned peak. Split completed readiness into child1 while preserving original ownership; mandatory physical acceptance remains active child2.
- [x] **ROOT CAUSE / SCOPE** — native meminfo/sysctl observations, not a guessed test outcome. Current actual headroom is below conservative whole-job admission. Existing public probe/qualified f7fa13e6 archive and original limits are read; no native command, root, clock, argv or artifact changed.
- [x] **ADDRESSED (readiness only)** — completed reading/admission evidence is retained and exact no-child status recorded. Quiet window requested under director RAM policy. Elapsed time is not confirmation. Actual fixed public command and all original full-input/answer/cleanup criteria remain child2.
- [x] **NO REGRESSION** — all R1299–1302 focused/linked results remain committed; no source/runtime or public contract edit. No first cut or reservation is renewed. Read-only placement12 preparation identifies appended top siblings 34–42; exact34 introduction traced to5ee04ff3 and partial34–38 history retained. No move/status/scope change or complete historical audit claimed there.
- [x] **LOCKSTEP** — frontier/pointer name actual pending child2 and resource question. Derived review records truthful deferred scope; full/native/source and later CI/remote ownership remains. Normal hooks/commit/brief0 and native no-background census before resource-wait handoff. Fresh session resumes from committed state alone; original guarded probe has not started.

## 2026-11-08 — Refresh complete linked book and API and repair the observed type-markup warning

`REASONBRAID-REPAIR-1302` · `PEER-COLLAB.4.4.13.5.2.2` · source: `docs/tasks/PEER-COLLAB.md`

current feature book and all9 workspace library references regenerate together through cargo xtask docs. Local lifecycle/call, compatibility and ZIP feature descriptions are now rendered with the complete linked API tree. The R1296 canonical record quotes its Rust generic type so the derived review page shows code instead of interpreting an unclosed HTML element.

**Limits:** this is linked artifact generation and focused documentation repair, not full CI, remote evidence, mailbox opaque-carrier/source/producer/terminal proof or overall feature qualification. Existing large search-index warning remains separately owned P2 at PEER-COLLAB.4.3.2.2.2.3.38.6, no performance claim or new failure. First warning retained, not rewritten as clean output.

**Documentation:** current

- [x] **ISSUE / OWNERSHIP** — director deferred complete linked rebuild during shared-host memory shortage. Resumed child2 owns actual docs generation and exposed documentation repair before any edits. Runtime ZIP unit committed first, avoiding holding completed work behind this larger job.
- [x] **ROOT CAUSE (WHY + WHERE)** — first actual renderer names unclosed host HTML tag in recent-changes. Case-insensitive rg pins raw `Arc<Host>` in the R1296 canonical record; git blame identifies a0465ab1. Markdown interprets its angle-bracket type parameter as HTML and lowercases the diagnostic tag name. The generator preserves source markup; no generator defect/change is inferred.
- [x] **FIX / ADDRESSED** — add inline code quoting at that one canonical record, derive book pages, run public complete linked command again. Actual final native0 and absence of unclosed-tag warning, plus rendered escaped code, verify the repair. Do not patch the generated review page by hand.
- [x] **NO REGRESSION** — all9 strict library docs and both API/book reference checks pass; API tree remains linked after rendering. Complete code/current feature pages render; no Rust/API contract, module selection, source hash, dependency or qualification-owner change. Known search warning is retained with its existing owner rather than masked by formatter suppression.
- [x] **RESOURCE / CUSTODY** — fresh stable native admission above6GiB, normal pressure and one build worker per job; no overlapping own heavy command. Both native guard receipts complete0/no memory stop, every result consumed and child reaped. Source/opaque-carrier native work has not started yet.
- [x] **LOCKSTEP** — task/index/pointer advance to required original full opaque native carrier proof, then placement12/source binding. Book record quote and derived review current; full/remote ZIP13.5.3 and receipt/census16.9.2/ 16.10.2 stay separate before next publication. Normal hooks/commit/brief0.

## 2026-11-08 — Verify declared ZIP filename encoding through Rust and public worker controls

`REASONBRAID-REPAIR-1301` · `PEER-COLLAB.4.4.13.5.2.1` · source: `docs/tasks/PEER-COLLAB.md`

original malformed declared-UTF8 filename now returns the named archive_unreadable refusal before decoding/path/content handling. Unflagged legacy and corrected UTF8 variants remain accepted with exact text/digest.

**Limits:** validates bit11/name_raw metadata exposed by pinned public ZIP API; no independent local/central-header consistency validator or filesystem extraction. Full CI/remote remains13.5.3; complete linked artifact refresh is immediate sibling2 after this clean commit. No dependency/pin/parser change.

**Documentation:** current

- [x] **ISSUE / OWNERSHIP** — R1290 source/controls were formatting-only. Parent tracked exact116-byte invalid declared filename and observed CP437 fallback acceptance. Child1 owned native proof before any command/repair.
- [x] **ROOT CAUSE (WHY + WHERE)** — retained actual old public worker accepts original flags2048/raw ffa92e747874. Current source checks public flags bit11 and name_raw UTF8 validity before name decoding; same exact public request now names filename refusal. Test hash fixes input identity; no dependency implementation or private ZIP procedure was inspected.
- [x] **FIX / ADDRESSED** — actual three selected Rust controls pass: invalid declared-name refusal, unflagged/corrected UTF8 positives and existing text/ binary exclusion plus traversal/nesting/ratio refusals. Fresh current worker public output independently confirms invalid/legacy/valid cases and the same content digest. All input paths/fixtures/stores remain repository relative.
- [x] **NO REGRESSION** — unchanged legacy decoding and valid Unicode text remain accepted; existing named safety refusals pass. No new filesystem extraction or generic ZIP parser added. Native guarded build/test complete0 and reap, one worker at a time, fresh RAM admission; no memory stop. Baseline source revision stays unknown rather than inferred from its timestamp.
- [x] **LOCKSTEP** — acquisition book replaces formatting-only wording with actual focused results and retained policy limits. Split runtime result from linked refresh before work; commit this verified unit before longer docs job. Tree/index/MEMORY select sibling2, derive pages, normal hooks/brief0. Published521c9c30 full/remote evidence does not qualify this changed source.

## 2026-11-08 — Qualify Core ID and schema17 journal compatibility on the resumed host

`REASONBRAID-REPAIR-1300` · `PEER-COLLAB.4.4.6.3.2.2.3.2.2` · source: `docs/tasks/PEER-COLLAB.md`

new mcl identifier and current journal schema17/CLI now have actual focused native proof. Exact old-writer outgoing-event INSERT shape remains supported without inventing missing original context. Retained earlier Node opens the journal migrated by the current binary, recognizes one expansion 0017 mailbox host calls, then reaches the intentionally unavailable server.

**Limits:** retained old binary revision remains unknown; no tag inferred from mtime. This is exact-binary journal-open and selected original DATA proof, not live enrollment, provider, server/restore compatibility matrix, producer, opaque-carrier, full CI or later-source remote qualification. No source change.

**Documentation:** current

- [x] **ISSUE / OWNERSHIP** — these native Core/CLI/old-writer/binary checks remained open after formatting and SQL-only schema controls. Leaf owned before resumed commands; source integration depends on completing them.
- [x] **ROOT CAUSE / SCOPE** — compile the actual public Core root/import paths and selected current journal tests. Public rollback driver creates private local identity and one bound, non-listening loopback endpoint for both runs; actual old log explicitly permits the one new expansion before handshake. Copied old binary was size/hash verified before target rebuild; no new old build, worktree, dependency-source inspection or inferred source revision.
- [x] **ADDRESSED** — actual focused cargo test commands above pass. Core controls cover distinct types, v7, prefixes, serde/parse kind refusal and display/debug. CLI reads schema17 plus actual WAL/FULL/integrity/counts. Event control retains exact original payload/version, competing-writer conflict, atomic terminal event behavior and old INSERT/missing-context replay.
- [x] **NO REGRESSION** — real old Node can open newly migrated schema17 and current Node also reaches past journal. Strict current call/DATA/lifecycle proof remains R1295/R1299, no claim of full suite or terminal/producer proof. First6GiB combined admission refused before any child. Small Core then ran with1.5GiB expected peak/4GiB admission; serial Node3GiB expected peak/5.5GiB admission leaves expected2.5GiB host headroom. Fresh binary build admits above 6GiB. Native trend guards complete/reap every child without memory stop.
- [x] **LOCKSTEP** — messages book replaces pending Core/CLI/old-writer scope with exact focused qualification and binary limits. Close completed DATA qualification parents; next ZIP runtime/linked-doc refresh remains13.5.2. Tree/index/MEMORY, derive pages, normal commit/hooks and brief0 before pivot.

## 2026-11-08 — Prove original lifecycle and final-state expiry regression on the quieter host

`REASONBRAID-REPAIR-1299` · `PEER-COLLAB.4.4.6.3.2.3.3.2` · source: `docs/tasks/PEER-COLLAB.md`

actual changed local host/call ownership and shared maximum helpers now compile and pass focused native controls. Removing only final post-state cut/runtime checks reproduces the expiry assertion failure; exact restored source passes. No production source changes remain from the negative control.

**Limits:** controlled lease7/state/HTTP/SQLite and +5000ms server offset. No actual issuer, VM/opaque carrier, source/credential/producer, terminal proof, accounting, complete feature/full CI or remote qualification follows. Core ID/CLI/old-writer/retained-old-binary2.2, ZIP and linked rebuild remain next. Original missing-tail issue was local as-of observation, not paid permission.

**Documentation:** current

- [x] **ISSUE / OWNERSHIP** — R1296–1298 saved source/controls with formatting only while director deferred builds. This leaf owns actual type/runtime proof before source integration and exact final-state-wait regression falsification. Director requests quieter-host retry; stable native RAM admission passes.
- [x] **ROOT CAUSE (WHY + WHERE)** — controlled checkpoint positively reaches the actual final state read after budget/pre-cut checks, holds its writer across a tightened as-of cut, then releases. With final cut/runtime checks removed, actual native assertion fails at host.rs expiry expectation. Restored source returns Expired; control keeps original deadline unchanged and creates no Host/intent/producer owner. Source restored byte-for-byte in finally.
- [x] **FIX / ADDRESSED** — actual cargo test --locked -p reasonbraid-node --lib node::mailbox::preparation::tests::preparation_and_host_attach_retain_one_origin_cut_and_hold_without_reconstructing_rows -- --exact --nocapture passes after restoring the already committed repair. Positive original aliases yield one intent/marker; oversized allocation makes no slot, competing allocations yield one consuming call intent. Canceled host intent/allocation retain claim/slot/full hold and refuse replacement; call may have zero DATA rows without losing its retained capacity.
- [x] **NO REGRESSION** — actual same lifecycle control retains original foreign/Offline/revoked-policy/missing-hold/duplicate/reopened-row refusal, unchanged local/server/monotonic cut, no ledger credit and Weak registry release despite retained handles. Host/local-intent/call-intent checks refuse runtime loss. Actual DATA test passes from restored-source binary, confirming strict original binding, serialized full maxima and no extra root debit after shared pure helper extraction. Full/native source qualification stays open.
- [x] **RESOURCE / CUSTODY** — one native child at a time, one Rust worker; guard receipts reason=completed with RED101/GREEN0/DATA0 and no cooperative memory stop. Every child result consumed/reaped. Earlier stopped resource admission is not recast as a run; fresh proof names its actual source/binary.
- [x] **LOCKSTEP** — book replaces formatting-only scope with actual focused RED/GREEN and lifecycle/DATA evidence while retaining opt-in limits. Close completed local owner parents, advance tree/index/MEMORY to required Core/ CLI/older-writer/binary compatibility. Derive pages, normal hooks/commit and clear brief before changing tasks. No push or full checkpoint in this slice.

## 2026-11-08 — Prepare deterministic expiry control across the final state wait

`REASONBRAID-REPAIR-1298` · `PEER-COLLAB.4.4.6.3.2.3.3.1` · source: `docs/tasks/PEER-COLLAB.md`

test-only checkpoint after the original budget and pre-wait cut/ runtime checks takes the actual state writer. The shared as-of checker must remain blocked until release after a conservative earlier cut, then refuse Expired. Original first cut is unchanged; no Host, intent or producer owner is constructed by this control projection.

**Limits:** formatting/source checks only. This control has NOT compiled or run; sibling2 owns actual missing-tail-check RED, restored GREEN and changed host/call lifecycle qualification. No heavy build launched after director's keep-waiting/continue-light-work reply; pre-change executable results cannot establish the changed behavior. Source/producer integration remains gated.

**Documentation:** current

- [x] **ISSUE / OWNERSHIP** — parent3 records the inherited as-of checker gap: cut/runtime were sampled before the final awaited state read. R1296 adds post-wait checks, but no actual delayed-state-wait control proves the repair yet. This leaf owns test preparation before edits; sibling2 owns execution.
- [x] **ROOT CAUSE (WHY + WHERE)** — Context::check_local can wait on its final state read after earlier local/SQL checks have passed. A pre-wait timestamp alone cannot establish expiry on return. The test-only synchronous checkpoint is placed after the second pre-wait cut/runtime checks and directly before that final awaited read, isolating this last wait from SQL scheduling.
- [x] **FIX** — retain exact original receive/runtime/journal/state/hold/run/ policy/scope in a private as-of Context projection with only a tightened cut. Checkpoint takes an owned writer on the same state lock and positively notifies the caller. Prove the read stays pending; release after the cut; require Expired and unchanged original deadline. Field/branch/helper are cfg(test) only. Pinned local future has no detached task on timeout/panic.
- [x] **ADDRESSED (preparation only)** — python3 -B scripts/project_env.py cargo fmt -p reasonbraid-node -- --check and git diff --check both exit0. Source review confirms checkpoint placement and retention of the actual state writer, positive reached/pending assertions, post-cut release and original-cut equality. The existing original HTTP/SQLite lifecycle control invokes it before local intent. Native type/runtime RED/GREEN is explicitly unexecuted.
- [x] **NO REGRESSION (pending runtime)** — no non-test field/branch/API or production behavior changes in this slice. Actual local-intent/call controls, policy/state/SQL-cancel/full-held/no-cycle and runtime-loss assertions remain. Required native control owner2 stays active before source integration; format checks and historical6bde89fd tests do not satisfy that dependency.
- [x] **PREMISE REVIEW** — update only reviewed host.rs and preparation/tests.rs source fingerprints. Program/profile/eight historical qualification owners and all other inputs unchanged. Static acknowledgement grants no runtime or source/action permission; the checker itself is unchanged.
- [x] **LOCKSTEP** — messages book distinguishes prepared deterministic control from pending native proof. Tree/index/MEMORY point to child2; Core/CLI/ZIP/ linked artifact/full/native/terminal verification remains separately owned. Derive review pages, normal hooks/commit, brief0 before further work.

## 2026-11-08 — Retain sealed original call slots before awaited allocation and intent

`REASONBRAID-REPAIR-1297` · `PEER-COLLAB.4.4.6.3.2.3.2` · source: `docs/tasks/PEER-COLLAB.md`

actual local-intent host retains private typed-key call objects before local/SQL waits. Allocating/Held/IntentClaimed/IntentRecorded phases, once-filled original returned hold/marker data and maximum survive cancellation or handle loss. Pending/intent handles have no public constructor, Clone, serde or factory from data/phase/lookup. Dispatch intent consumes pending handle; separate source/current-server/producer/completion proof remains.

**Limits:** formatting/source review only, new source/control NOT compiled/run. Mandatory3 owns actual new host/call/cut/cancel proof before source integration; Core/CLI/older-writer/old-binary2.2 remains deferred at director request. No paid source start, resource refund, root/generic reservation or runtime selection. Unknown/failed allocations stay counted; resolution remains3.3. Practical1024 retained-slot ceiling is an explicit operational bound, not measured per-host physical RAM or guaranteed throughput. No heavy job launched.

**Documentation:** current

- [x] **ISSUE / OWNERSHIP** — local host intent has no actual private call roster or sealed pending/call-intent owner; raw Journal returned data must never substitute. Parent3.2.3.2 owns source before edits and records concrete typed key/maximum/cancel/full-hold/no-cycle contract. Preserve existing gates.
- [x] **ROOT CAUSE (WHY + WHERE)** — existing original-bound DATA API chooses no actual Node call owner. New private roster on actual Host owns each slot before first local/reservation await, bounds count by original held calls and 1024, and refuses allocation after cut/runtime loss. Slots have no strong Host/Node backreference; handles can retain both without a registry cycle.
- [x] **FIX** — reserve_local_call privately chooses mcl key/maximum and registers Allocating before checks/SQL. Observed native returned data is kept in OnceLock before any later awaited check. Pending handle is returned once only after post-wait local checks/Held assignment. Its consuming record_local_intent claims before waits, retains actual marker data before post-write checks and returns sealed local intent with no final await. Source/paid admission is absent. Root count includes all unresolved slots; error/drop/cancel cannot clear, refund or retry them through this interface.
- [x] **SHARED VALUE CONTRACT** — extract existing DATA maximum checks into crate-only associated helper; Node uses exactly the same finite/one-call/ wall/2MiB request/response checks before registering a slot. Original DATA API invokes it too; old predicates/limits unchanged. This is pure value validation, not a new scope, permission, admission or public budget dimension. Pure immutable-root bounds are shared too. Before registration, checked totals include every retained slot's full six-dimension maximum, not just successful data rows. A known oversized request refuses without creating a slot; unsupported root byte multiplication also refuses before registration.
- [x] **ADDRESSED (implementation only)** — cargo fmt -p reasonbraid-node -- --check and git diff --check exit0; public export paths for all new handles/phase checked. Expanded actual original HTTP/SQLite fixture prepares competing call allocations, exact original data, consuming intent, retained capacity/no credit, oversized pure request/no-slot, fourth original canceled behind SQL writer with retained slot/no data row, full outer hold/Dispatched history, runtime loss/no cycle. These new controls have NOT executed. Existing6bde89fd actual DATA result and pre-change attachment baseline remain historical, not changed-source proof.
- [x] **NO REGRESSION (pending runtime)** — Root/ordinary/generic ledgers and source/worker selection unchanged; no native source or payload parsing added. Original missing-hold/reopen/foreign/Offline and new local-intent controls remain. Shared value helper refactor is source-equivalent predicates only; actual DATA and new lifecycle controls must rerun at next suitable window. Final-state-wait cut regression is still explicit owner3; no claim it ran.
- [x] **PREMISE REVIEW** — exact six changed Node inputs and one new private call module reviewed: shared value helper, actual host roster/local slots, three public export lists and existing control extension. Update only those hashes; labels/profile/eight historical qualification owners unchanged. Checker unmodified; static drift acknowledgement grants no runtime permit.
- [x] **LOCKSTEP** — messages book documents exact consuming/data-only APIs, unknown/full-held count, 1024 ceiling, no-reset/source/known-proof boundaries and formatting-only scope. Tree/index/pointer select required lifecycle3, queued Core/CLI/ZIP/linked/full/native/terminal remain owned. Normal hooks, derive/book/commit/brief0 precede further work; no opt-in/push/paid I/O.

## 2026-11-08 — Retain one actual host local-intent claim through waits and cancellation

`REASONBRAID-REPAIR-1296` · `PEER-COLLAB.4.4.6.3.2.3.1` · source: `docs/tasks/PEER-COLLAB.md`

source adds actual Host shared local phase Attached/IntentClaimed/ IntentRecorded and sealed MailboxHostLocalIntent returned once. Claim precedes local validation/marker awaits; aliases cannot repeat it. Original context/ hold/cuts stay retained. As-of Prepared then Dispatched checks bracket the existing strict local marker; final phase assignment/return has no await. Handle aliases expose the actual original attachment, never another intent.

**Limits:** formatting/source checks only for changed implementation/control; actual runtime3 remains mandatory. No paid start/current server CheckStart, source/credential/native Child/provider/join/usage/credit permit. Even an explicit local-check failure retains the claimed state/full hold; no reset or implicit retry is provided. Separate original known-unused/completion3.3 must resolve it. Current worker/channel/profile/source selection unchanged.

**Documentation:** current

- [x] **REPRODUCE / ISSUE** — actual attachment has one context and immutable first cuts but no shared local intent phase or once-returned sealed handle. Before source changes, retained current6bde89fd prebuilt Node executes exact preparation_and_host_attach_retain_one_origin_cut_and_hold_without_reconstructing_rows: native0,1passed/0failed/0ignored/178filtered. Full actual controller/SQLite/ lease-offset witness retained at host-attachment-baseline.json under the R1295 custody directory. That is baseline, not execution of this new code.
- [x] **ROOT CAUSE (WHY + WHERE)** — attachment aliases share `Arc<Host>` but previously had only as-of Prepared checking. Shared Tokio phase mutex now chooses intent before checks/writes can suspend; drop/cancel cannot erase that transition. Context retains Weak runtime, not a Node/slot backreference. Returned handle is private/no Clone/serde/public constructor or row/phase lookup factory. Data phase observations never mint physical/source owners.
- [x] **FIX** — record_local_start_intent serializes first claim; failed or canceled work leaves IntentClaimed, original hold and first clock cuts intact. Final lifecycle lock precedes as-of Dispatched checking; no await between successful final check/phase assignment/return. Preparation uses the same factored existing checks, with fresh cut/runtime samples after the final awaited state read as well. Earlier helper's last cut sample preceded that wait; source-local gap/repro/actual follow-up is explicitly owned under3.
- [x] **ADDRESSED (implementation only)** — cargo fmt -p reasonbraid-node -- --check and git diff --check exit0. Root/module public exports verified for both new types. Formatting proves no type/runtime outcome. Existing HTTP/SQLite control is extended with competing actual aliases, one original marker, a third actual original canceled behind SQL writer, retained claimed phase/full hold/Prepared history/no reset, fixed cut and dropped-runtime refusal. Original missing-hold/reopen/foreign/Offline/no-cycle controls remain. Touched controller closure expanded for readable named copies/branches.
- [x] **NO REGRESSION (pending execution)** — before-change baseline passes; changed source/control has not run. No new root reserve, deadline renewal, ordinary host scope, source producer or accounting release. Parent/current Call data code is unchanged; exact6bde89fd focused result is not promoted to this changed host implementation. Required new concurrent/cancel/late-state- wait/runtime controls remain3 in the later confirmed resource window.
- [x] **PREMISE REVIEW** — exact five Node source inputs reviewed: host local lifecycle, three public re-export lists and existing control extension. Update only their static source hashes. Program/profile/eight historical qualification owners/all other hashes remain unchanged. Checker unchanged; static drift acknowledgement grants no runtime/source/action permission.
- [x] **LOCKSTEP** — messages book documents local phase/claim/no-reset example, conservative failure/cancel and unrun changed-control scope. Tree/index/ MEMORY preserve director keep-waiting/light-work instruction and deferred Core/CLI/ZIP/linked-artifact/full/native/terminal scopes. Normal hooks/book/ commit/brief0 before next sealed call-owner light slice, no producer opt-in.

## 2026-11-08 — Qualify focused mailbox call behavior and Node schema opening

`REASONBRAID-REPAIR-1295` · `PEER-COLLAB.4.4.6.3.2.2.3.2.1` · source: `docs/tasks/PEER-COLLAB.md`

no source change. Exact clean6bde89fd now compiles Core/Node/adapter for the selected mailbox control and passes it. Current prebuilt Node test also opens schema17 and verifies the existing durability profile. Replace formatting-only book statements for these two measured scopes only.

**Limits:** Core ID unit bank, actual rb-journal CLI, older-writer integration and retained old-binary rehearsal remain2.2. No full checkpoint, strict lint, native source/VM/host/producer/accounting or remote pass. Published source remains521c9c30; current local code does not inherit its qualification.

**Documentation:** current

- [x] **OWNERSHIP / ADMISSION** — director says try again/host quieter. Clean main6bde89fd ahead11; native initial10.76GiB free/55.16% used/pressure1. Fresh three-sample admission10.912/10.913/10.938GiB passes conservative expected3GiB/minimum6GiB/at-most80% gate. One worker/test thread, one heavy job, original above90/rising guard unchanged. Cleanup record same day/not due.
- [x] **ACTUAL RUST CONTROL** — project_env cargo test --locked -p reasonbraid-node --lib mailbox_calls_bind_original -- --nocapture native0. Actual compiled test journal::mailbox::budget::tests::calls:: mailbox_calls_bind_original_and_serialize_full_maxima_without_another_root passes:1passed/0failed/0ignored/178filtered. This executes Prepared refusal, finite maxima, concurrent exhaustion, original/policy change, strict intent, no credit and unchanged full root/ordinary/generic ledger assertions. No Rust compiler warnings/failures in complete retained output. Guard child reaped0/completed/no stop; actual13:30:45-to13:31:10Z, not a benchmark claim.
- [x] **CURRENT NODE OPEN** — same newly built current test binary, SHA256 e4cefe72017b4c7403797cc2889e95a5d2c40a3452856e26d36f33f3d8d09237, runs exact journal::tests::open_applies_and_records_the_durability_profile through project_env: native0,1passed/0failed/0ignored/178filtered. Prebuilt command needs no compilation; declared256MiB estimate with3.05GiB free is admitted independently of the requested heavy-job window. This is schema/durability behavior, not a CLI or actual older-binary observation.
- [x] **CAPACITY HOLD** — first following Core-job admission refuses before any child starts. Native three samples then3.058/3.028/2.987GiB available, 87.26/87.39/87.55% used/pressure1. No causal allocation attribution made. Request five-minute window/minimum6GiB for remaining serial focused checks; director answers keep waiting/continue light work. Heavy compilation/rebuild stays deferred; no window confirmation inferred. Save completed evidence now.
- [x] **EVIDENCE / LIMITS** — receipts, full logs and consumed-node-focus.json under target/mailbox-call-qualification_2026-11-08/focus-jfxmcxo0/. Before any binary-target rebuild, copy/size/hash-verify existing rb-node/rb-journal into same directory; retained-binaries.json records exact bytes/hash and explicitly does not infer source revision from mtime. Do not promote them into exact-tag evidence. Native/CLI/older-writer/old-binary claims require remaining actual controls. No extra whole-library/full suite between implementation slices.
- [x] **LOCKSTEP** — book points to actual focused data-ledger and schema proof, preserves unrun ID/CLI/old-binary/ZIP/linked-artifact/full scopes. Tree/index/ MEMORY select remaining2.2, distinguish complete job from admission hold, normal hooks/book/commit/brief0 before any wait. No source/activation/push.

## 2026-11-08 — Export the new mailbox call identifier through Core

`REASONBRAID-REPAIR-1294` · `PEER-COLLAB.4.4.6.3.2.2.3.1` · source: `docs/tasks/PEER-COLLAB.md`

explicit Core root public re-export includes MailboxCall and MailboxCallId, making the documented root path available to Node imports.

**Limits:** bounded source interface correction only. No Rust compiler or runtime success inferred from rg/format/hooks. Actual new ledger, ID, Node/SQLx/open/ older-writer controls remain immediate2.3.2; no heavy build, VM or provider.

**Documentation:** current

- [x] **REPRODUCE / ISSUE** — on clean5c5c1d49, rg for MailboxCall/Id in core/lib.rs exits1/no matches, while identical declaration/import comparison in core/id.rs and Node calls.rs exits0. The new public family exists inside private mod id, but Node imports reasonbraid_core::MailboxCallId.
- [x] **ROOT CAUSE (WHY + WHERE)** — Core uses an explicit pub use id list, not a wildcard. R1293 updated id.rs declarations/test matrices but omitted that actual public facade. This is source-backed unresolved-interface diagnosis; formatting and the passed mandatory hooks never checked it.
- [x] **FIX** — add both family marker and alias to the existing Core pub-use list, then apply formatter wrapping. No constructor/capability, generic scope, data bound, body, Node workflow, schema or runtime selector changes.
- [x] **ADDRESSED (source verified)** — same rg now exits0 and shows the actual public-use line with both names; cargo fmt -p reasonbraid-core -- --check and git diff --check exit0. Existing ID and prepared Node controls will exercise the import under2.3.2. No redundant export-list test is added.
- [x] **NO REGRESSION (scoped)** — diff is the explicit root re-export plus formatter wrapping only. Core ID behavior and Node ledger logic untouched; actual type/runtime outcome remains pending, not promoted by source review.
- [x] **LOCKSTEP** — book states the concrete root path and pending runtime; tree/index/MEMORY preserve actual required resource-window checks. Core facade source is explicitly reviewed; the static guest premise checker's limited core-file inventory is not called a full dependency proof. No fingerprint/qualification label is renewed for this re-export. Normal hooks/book/commit, brief0 and native handoff census before stopping.

## 2026-11-08 — Implement original-bound finite mailbox call ledger DATA API

`REASONBRAID-REPAIR-1293` · `PEER-COLLAB.4.4.6.3.2.2.2` · source: `docs/tasks/PEER-COLLAB.md`

Journal reserves exact original-bound call maxima and records one strict possible-dispatch intent under existing full mailbox hold. Distinct MailboxCallId/mcl uses id_family; actual future owner chooses its typed key before awaiting the data API. Frozen hold is not reserved again. Bounded16-row history pages charge every unresolved maximum; checked aggregate arithmetic, exact row/type/canonical ID/time checks and post-wait policy/original/time checks precede insertion. Marker requires exact saved call equality.

**Limits:** implementation and formatting only; no Rust type/runtime result yet. Prepared focused async ledger control and extended core ID cases are NOT run; immediate2.3 owns actual execution/migration/open/compatibility when resources permit. Nine earlier SQLite schema controls qualify only storage structure. No live call/host owner, source selection, producer, measured usage/refund, completion or second root debit. Native carrier/source/live/terminal/full feature gates remain their original owners. No heavy build, VM or provider.

**Documentation:** current

- [x] **REPRODUCE / ISSUE** — schema47b3440c has immutable original-bound call/intent tables with9 actual SQLite controls, but no coherent original- bound aggregate data operations. Generic host scope remains thread-only; concrete decomposition3.2.1/2.1 owns this API before source changes.
- [x] **ROOT CAUSE (WHY + WHERE)** — own mailbox budget boundary already checks complete original/full root/policy and post-lock clock for Dispatched state. Its checked seam is made sibling-visible without changing its logic; new calls module invokes it before/after waited history scanning. Only the pure HostBudgetLimits finite six-dimension value contract is reused, not generic persisted scopes, owners, marker facade or another reservation.
- [x] **FIX** — reserve_mailbox_host_call accepts original hold, prechosen typed call ID, protected policy name and finite maximum; BEGIN IMMEDIATE serializes checked totals/insertion. record_mailbox_host_call_dispatch compares exact stored call/original and writes once under renewed as-of checks. Unknown cancellation/commit cannot count unused or refund a maximum. Row snapshots remain cloneable DATA and cannot construct actual live execution ownership. Fixed dedicated request/response caps are2MiB each, matching owned mailbox provider contract; checked aggregate byte bounds derive from original calls. Source/profile identity binding remains later4, not established by constants.
- [x] **ADDRESSED (implementation only)** — cargo fmt -p reasonbraid-core -p reasonbraid-node -- --check exits0. Formatting establishes no types or runtime outcome. New Rust control prepares Prepared refusal, invalid call/ token/wall/byte maxima, concurrent original exhaustion, altered hold, current disabled policy, strict duplicate intent, no credit and unchanged root/ ordinary ledger/generic scope checks. New ID joins existing brand/prefix controls. Actual test execution is deliberately pending2.3, not implied passed.
- [x] **NO REGRESSION (pending runtime)** — original boundary body and full mailbox root storage/admission remain unchanged. New rows add no ordinary attempt/scope or root debit. Finite source bytes do not widen generic/task profiles. Structural schema9-control result is historical to this API change, not evidence the new Rust algorithm runs. Actual focused Rust/SQLx/cancel/ fault coverage and later full qualification stay tracked; no broad suite now.
- [x] **PREMISE REVIEW** — review six modified/eight total Node source paths: data module/wiring, sibling visibility, exports and prepared control. Core ID diff adds only new branded family and two existing test-matrix entries; this explicit review exceeds the static checker's limited core-file inventory. Update only changed/new Node source hashes, keep profile/program/eight historical qualification owners and all other fingerprints unchanged. Static drift acknowledgement supplies no renewed runtime/action permit.
- [x] **LOCKSTEP** — node-journal book documents exact APIs, data-only example, bounds and pending runtime; messages attachment contract remains future-only for actual owner/source. Tree/index/pointer select mandatory2.3 and record director's later quiet window/light work. Normal hooks/book/commit/brief0, no source push or full/remote qualification inferred.

## 2026-11-08 — Add immutable mailbox call-hold and dispatch-intent storage

`REASONBRAID-REPAIR-1292` · `PEER-COLLAB.4.4.6.3.2.2.1` · source: `docs/tasks/PEER-COLLAB.md`

additive journal schema17 creates mailbox_host_call_holds bound to the existing local hold and exact mailbox command/attempt pair, plus once-only mailbox_host_call_dispatches DATA. Six exact finite integer maxima, one call, positive wall allowance, zero token/byte hard ceilings and immutable retained rows. No old table/schema definition is changed. New tables start empty.

**Limits:** structural SQLite checks only; no aggregate admission API, paid-launch or live producer/custody authority, known usage/refund or root reservation. Actual Rust SQLx/open/CLI/older-writer checks remain2.3 when headroom permits; updated Rust schema assertions are formatted, not run. API2.2/live3/source4/ terminal3.3/full5 remain owned; full/remote publication requires its own gate.

**Documentation:** current

- [x] **REPRODUCE / ISSUE** — current embedded schema16 has mailbox root/attempt full holds but no mailbox per-call maximum or dispatch-intent relation. Ordinary host scopes reference ordinary attempts and cannot bind a mailbox original. Parent3.2.1 maps concrete interfaces and original goal mechanisms; child2.1 owns this new dedicated storage before source changes.
- [x] **ROOT CAUSE (WHY + WHERE)** — migration0006 host scopes require ordinary attempts; mailbox attempts/local holds are distinct0012/0015 relations. Add0017 rather than changing historical checksummed migrations or fabricating ordinary thread rows. Composite mailbox_operations FK checks the exact pair; both local-hold references plus same-row insertion guard require the exact full hold. SQL rows are DATA, never a live original owner or proof that a provider ran.
- [x] **FIX** — finite integer/type CHECKs, immutable update/delete guards and fresh-key insertion guards on both new tables; one original-key index. New hold maxima do not debit/release the mailbox root. The next API must enforce atomic aggregate/policy/current-original gates; schema alone cannot. Advance11 current Rust version expectations and illustrative CLI output to17; retain all historical migration contents and channel8/7/profile selections.
- [x] **ADDRESSED (verified)** — project_env check_script_controls.py --run test_mailbox_host_schema.py exits0;9 focused controls pass against real in-memory SQLite. Fresh0-to17 and seeded16-to17, existing table definitions/ local-hold row preservation, exact original pair/missing full hold, finite integer/negative/NULL/fraction/overflow maxima, immutable/replay and dispatch binding, replacement and transaction rollback are exercised. Minimal parent fixtures are SQL-valid DATA, not authenticated/runtime-valid command proof.
- [x] **NEGATIVE CONTROL / CORRECTION** — added REPLACE control initially fails both table subcases (IntegrityError not raised): SQLite only runs replacement delete triggers with recursive_triggers enabled. Official source: https://www.sqlite.org/lang_conflict.html. Fresh-key BEFORE INSERT guards now reject replacement before conflict handling under unchanged connection policy; same control and complete focused bank pass. Earlier fixture placeholder-count errors were corrected to explicit named-column construction before final run. A second independent control exposed that separate local-hold references plus the operation-pair FK alone permit crossed SQL-only local-hold parents. New same-row original-bound insertion guard rejects them; distinct call IDs keep the controls independent. No older table constraint is altered.
- [x] **NO REGRESSION** — focused upgrade compares all old non-internal sqlite_master definitions byte-for-byte and original local-hold contents; foreign_key_check is empty. Failed call/marker transaction leaves neither row. cargo fmt -p reasonbraid-node -- --check exits0. This does not exercise SQLx, native WAL/FULL profile, binary rollback, provider execution or runtime source.
- [x] **PREMISE REVIEW** — review exact new migration and11 Rust diffs: every Rust edit changes only existing current schema16 expectations to17. Update only those source hashes plus new migration in guest_action_premises.json; profile/program/eight historical qualification owners and all other source hashes stay unchanged. Checker remains unmodified; review is static drift acknowledgement, not renewed runtime/action/native qualification.
- [x] **LOCKSTEP** — node-journal book describes data-only rows/limits and explicitly labels schema17 CLI output expected after rebuilding, not observed through current old binary. Tree/index/pointer retain light-work instruction, immediate API, focused native follow-up and deferred ZIP/book/full scopes. Derive book, normal hooks/commit/brief0/clean before next child.

## 2026-11-08 — Decompose original mailbox call custody against existing interfaces

`REASONBRAID-REPAIR-1291` · `PEER-COLLAB.4.4.6.3.2.1` · source: `docs/tasks/PEER-COLLAB.md`

source-backed implementation plan only. Split durable bounded call data, sealed live start/call ownership, original source integration and later full verification. Original full root hold is reused; current attachment, profile and source DATA do not become paid-launch or completion permission.

**Limits:** no executable/schema/API behavior changes, new reservation, native source/VM/provider starts or qualification. Full opaque native carrier proof remains original owner before producer integration; known-unused/terminal completion/accounting proof remains3.3. Existing generic host APIs stay intact.

**Documentation:** current

- [x] **ISSUE / OWNERSHIP** — original3.2 explicitly required decomposition against concrete attachment/profile seams. Clean63447c4b retains ZIP source with formatting only. Director replies use a later quiet window and continue light work/defer rebuild; this contract preparation is independent of the resource-gated ZIP execution/linked-artifact work, which retains13.5.2.
- [x] **SOURCE CONTRACTS** — own node/mailbox/host.rs keeps one Context with receive Arc, Weak runtime, Journal/state, original MailboxLocalHold, policy path, run and first monotonic cut. MailboxHostAttachment has alias-only lookup and as-of local Prepared checking; it has no start/call owner. Preparation state records binding/hold/closure/host; existing aliases cannot close around attached host custody. Profile/source files expose protected DATA and final exact user-input association, not held credential/request or dispatch proof.
- [x] **LEDGER BOUNDARY** — journal/mailbox/budget.rs and budget/boundary.rs already enforce original full root/attempt, current protected policy and post-lock time. record_mailbox_budget_dispatch is strict Prepared-to-Dispatched DATA; check_mailbox_budget_startup rechecks after that marker. New call data must bind exact command/attempt/full immutable hold and retain unresolved maxima; no second mailbox root debit or generic root scope is allowed. MailboxResources meters calls/input/output tokens/wall time. Private finite request/response/capture bounds come from the dedicated source/profile contract; they cannot be invented as new public metered dimensions.
- [x] **WHY GENERIC OWNERS CANNOT BE SUBSTITUTED** — owned generic host_budget scope.rs joins ordinary attempts/operations/commands and decodes thread ReservationReference; migration0006 references ordinary attempts. Its call admission requires that original scope/Dispatched attempt. Mailbox holds and attempts are distinct tables (migrations0012/0015). A fabricated ordinary row or second generic supervisor reservation would change identity/accounting. Reuse a pure finite arithmetic value/helper only after its full contract is checked; do not route mailbox through generic persisted scope/start owners.
- [x] **CLOCK / FAILURE CONTRACT** — preserve first server/local/monotonic cuts and current policy/runtime state through every waited boundary. Once-only private intent precedes irreversible awaits; cancellation/uncertain durable commit must retain original live custody/full hold and cannot authorize retry. Durable rows/receipts/SDK matches never reconstruct actual process ownership. No local as-of check becomes server CheckStart or source/producer permission.
- [x] **COVERAGE / CHECKS** — parent's mechanism-to-child table covers original finite root/call bounds, once-start/possible dispatch, source/current gates, clocks/uncertainty and original custody. Child2 must re-read migration/open/ rollback contracts before minimal schema selection. Journal::open uses embedded additive migrations with reviewed older-writer tolerance; schema assertion is currently16, not the older15 in historical attachment evidence. Book links and git diff --check pass; normal mandatory docs hooks remain enabled. This is source/interface review and planning, not runtime behavior verification.
- [x] **LOCKSTEP** — messages book distinguishes future call ownership from current attachment; tree/index/pointer select child2 as light preparation and preserve deferred13.5.2/full verification. Original native/public/terminal gates and submodule implementation/pin boundaries are unchanged. Normal commit/brief0/clean before next source slice.

## 2026-11-08 — Validate declared ZIP filename encoding through public metadata

`REASONBRAID-REPAIR-1290` · `PEER-COLLAB.4.4.13.5.1` · source: `docs/tasks/PEER-COLLAB.md`

prepared worker check of public flags().as_u16() bit11 and name_raw() before decoding/path/content handling; invalid declared UTF8 refuses archive_unreadable. Unflagged legacy names keep their prior decoder. Add exact116-byte retained fixture/hash plus unflagged/valid UTF8 controls.

**Limits:** implemented with formatting only; type/runtime execution NOT verified. Shared host remains93–94% used/pressure2, about1.5GiB available. No heavy compilation/render started; two-minute quiet window with4GiB free requested. Immediate13.5.2 owns focused execution and deferred clean-R1289 linked-artifact refresh; source read/preparation proceeds independently of that refresh. Full/remote13.5.3 is later with16.9.2/16.10.2 before source publication. No ZIP local/central consistency validator, filesystem extraction, dependency update, submodule implementation inspection or pin change.

**Documentation:** current

- [x] **REPRODUCE / ISSUE** — exact retained input re-materialized exclusively below target/zip-encoding_2026-11-08/public-6juu1fof; bytes/hash match tracked fixture. Existing target/debug/reasonbraid-extract public stdin JSON request exits0 and returns derived text rather than refusal. baseline.json preserves actual command/status/output/hash; binary predates this source change.
- [x] **ROOT CAUSE (WHY + WHERE)** — own extract_zip previously consulted only fallible decoded name(), which succeeds for this input. Published pinned9.3 public ZipFile/ZipFileFlags docs expose flags/as_u16 and raw filename bytes; no implementation read is required. APPNOTE6.3.10 section4.4.4/AppendixD requires UTF8 with bit11. Public decoder success alone does not establish it. Public docs captured in the same evidence directory, source URLs in book.
- [x] **FIX** — explicit raw-name UTF8 validity check for flagged entry metadata before existing decoded-name safety and bounded-content logic. No new parser, dependencies or error vocabulary. Invalid names do not enter error text.
- [x] **ADDRESSED (implementation only)** — cargo fmt -p reasonbraid-extract -- --check exits0 after applying the formatter's requested wrapping. Exact retained fixture is a new regression control; actual execution remains13.5.2. Formatting establishes no type/runtime outcome or verified behavior repair. Independent Python zipfile public controls validate the test premises: original declared-UTF8 filename raises UnicodeDecodeError; unflagged legacy and corrected UTF8 variants both read exactly b'text', corrected name is é.txt. Actual independent-fixture-controls.json is retained beside baseline.json; this is not execution of the changed Rust implementation.
- [x] **NO REGRESSION (pending runtime)** — existing positive Unicode, binary, nesting/traversal/ratio controls unchanged; new same-input legacy/valid UTF8 positives prepared. No runtime pass inferred; focused run is first action under13.5.2 after resource admission. No broad suite between these slices.
- [x] **LOCKSTEP** — book states policy/examples and format-only qualification; tree/index/pointer retain immediate execution owner/resource gate, deferred linked artifacts and later full verification. Normal hooks, commit, empty brief and clean state precede resource wait. Original R1289 book links pass; full renderer is explicitly deferred, not silently counted as completed.

## 2026-11-08 — Align remaining build-book qualification prose with consumed CI

`REASONBRAID-REPAIR-1289` · `PEER-COLLAB.4.4.13.4.2.2.2.2.2.2.2.2.2.3.16.11` · source: `docs/tasks/PEER-COLLAB.md`

identified API-artifact, compiler-setup, original failed-publication and workflow paragraphs now distinguish historical early probes/7e64a44f failures from actual later521c9c30 qualification. The canonical scanner CI paragraph retains its original installation-only limits while naming later mandatory-gate proof. Later local54cfe453/68d9f0ae receipt/census source stays focused-only pending16.9.2/16.10.2, not retroactively full-qualified.

**Limits:** documentation alignment only; no runtime, workflow, dependency, version/profile or ledger freshness changes. Four historical runtime causes, search-size owner38.6 and other unqualified feature scopes retain owners. Current qualified published source remains521c9c30; no new source push now.

**Documentation:** current

- [x] **ISSUE / SOURCE** — bounded current annex paragraphs still said API job remote result, compiler installation, diagnosis/browser and full workflow outcomes pending after R1287 consumed exact actual source521c9c30. Original paragraphs have no separate current-revision scope; source/top current status disagreed. Compare retained full logs/artifact receipts/annotations under target/publication-repair_2026-11-08/qualified-cfufzdtq/.
- [x] **CORRECTION** — use explicit original-probe/at-that-publication language, identify actual521c9c30 component outcomes, and retain changed-local-source deferred verification. No historical failure is rewritten as a pass, no installation-only control promoted to runtime/security proof, no broader source or release qualification implied. No whole-book/history audit.
- [x] **CHECKS / LOCKSTEP** — source diff/fact comparison and derived book review checked; bash scripts/check_book_links.sh exits0. Normal mandatory docs/ownership/link hooks remain enabled. Complete linked book/API artifacts will be refreshed on the clean committed source before ZIP work; this is not a new full checkpoint or remote qualification. Tree/index/pointer select existing public ZIP encoding owner13.5; no submodule internals or pins may be inspected/changed. Normal commit/empty brief/clean before next unit.
