---
answers:
  - Which plain replay fields must caller-retirement coordination preserve?
  - Does the plain replay retirement fixture qualify node dispatch or billing?
  - How is plain replay's caller-retirement baseline reproduced?
  - Which adjacent suites qualified the retained plain replay repair?
---
# Plain replay caller coordination: original baseline and bounded repair

- **Type:** qualified original-product baseline, focused repair and adjacent confirmation
- **Owner:** PEER-COLLAB.4.3.2.2.2.3.20.6.4.2
- **Checkpoint leaf:** PEER-COLLAB.4.3.2.2.2.3.20.6.4.2.1.1
- **Repair leaf:** PEER-COLLAB.4.3.2.2.2.3.20.6.4.2.1.2
- **Adjacent confirmation leaf:** PEER-COLLAB.4.3.2.2.2.3.20.6.4.2.2 (DOC-0292)
- **Work units:** REASONBRAID-DOC-0288 baseline; REASONBRAID-REPAIR-0753 qualified focused repair
- **Date:** 2026-10-22
- **Named original:** b66453830b8e70a7dbe20c4d23ee280a71bb8355
- **Custody:** target/peer_plain_replay_r0753/
- **State:** original baseline committed by DOC-0288; full PNT resumed on 2026-10-22. R0753 focused PostgreSQL, strict lint/library, source preservation and native closure qualify on 2026-10-23; adjacent confirmation remains separate.

## The original replay contract

The ordinary POST /v1/nodes/replay branch calls
replay_command_in_one_transaction. Its target tenant guard is Shared. The
allow_possible_duplicate branch dispatches to a separate writer and is outside
this repair. Prune and adjudication also retain their separate owners.

The original plain writer binds its locked inbox selection to tenant, node and
command. Missing, live and possibly executed earlier-incarnation commands retain
their established refusals. Successful replay clears the quarantine fields,
refreshes the decision time and current target revocation epoch, and obtains a
new cursor from the durable high-water allocator. It changes no payload,
admission reference or delivery history. Its admission, target mutation and
administrative effect commit together; the effect and response use the same
database time. The target mode remains Shared because replay does not change
authority or advance the tenant's epoch.

The original post-guard body, beginning with its database-time read, is 4946
bytes, SHA256 1b9804fe68d41a84222179eec5e20d10c1ee84a2feb61e4891cf3aa41d42b584.
Its exact copy and the full 5446-byte writer are frozen in custody before
production mutation. This is a preservation boundary, not permission to refresh
other cached decision facts or rewrite replay history.

## The owned authority gap

R0747 already qualifies the two plain replay lifetime races through public HTTP:
a queued request can apply after its foreign calling role retires, and an
earlier admitted request fails to retain that caller's retirement coordination
through its effect commit. The live and fresh-retired counterparts pass.
The full seven-kind source regenerates through admin_node_recipe.py; its
published42,614-byte fingerprint remains
8913820bcd82f5e82d75adfd8b7d3fe639ca825796cd349813b99b9511f52ac4.
The original qualification and exact fixture limits remain in
docs/decisions/2026-10-06_node-administration-caller-retirement-baseline.md.

R0753 owns this verb only. The intended repair uses the existing minimal
principal routing and retained guard engine: target and distinct caller
identity/retirement scopes Shared, fresh routing/liveness before admission, one
15-second operation budget. A retired caller is refused before admission with
403 and no invented receipt; changed caller bindings receive a typed conflict.
These are the intended requirements; native qualification must precede closure.

A scoped public Git comparison also finds the complete 5446-byte plain writer
and 2561-byte ordinary HTTP handler byte-identical between R0747's named original
and this baseline's named original. target/peer_plain_replay_r0753/historical_plain_continuity.json records
those hashes. That supports the historical oracle; it does not replace the new
native baseline or claim whole-program identity.


## Narrowed original producer

The four matched orders are promoted through the already qualified R0750
fixture structure, retaining R0747's plain replay premise. A and B are real
public Human/Role enrollments; published trusted Rust issuance gives B's role a
finite A TenantAdmin grant. Actual PostgreSQL blocker edges identify the queued
target-guard and earlier effect-INSERT waits. All HTTP/holder tasks are consumed
before the assertions. Structured independent snapshots preserve source/parent
authority, caller retirement, admissions/effects and complete target rows.

The stored inbox row is enqueued through the public channel API and then given
the explicit controlled quarantine. Its work-admission metadata is NULL. This
qualifies stored inbox administration, not runnable dispatch, a provider, a node
journal, a real handshake or a billing outcome. The replay assertions preserve
every inbox field except the five existing mutation fields and bind the new
cursor to the durable high-water row and the response/admission/effect times.

The generated narrower diff is untracked. Recover the exact original program
and run its historical source-preservation checker:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admin_plain_replay_recipe.py target/FRESH-plain-replay/baseline.patch
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/plain_replay_source_identity.py --from-git target/FRESH-plain-replay/source.json
```

The original 643-line/24,287-byte program is an exact prefix of authored R0753.
The recipe keeps its structured observations and excludes only later controls
with Shared holders. It registers the module against DOC0287. Cold generation with
the archive absent reproduces all 25,774 published bytes, SHA256
`1ec35117968461b76dd037e6753bdaf55ea56d969f95a3c2d10c50aea59986c5`;
the raw 25,775-byte form has one additional blank context space. Six standalone
Git operations verify the complete original/expanded suite and module extent,
including deletion/recreation.

The source checker also regenerates its controls instead of retrieving an old
patch blob. Its explicit --from-git mode checks the DOC0288/R0753 authored pair
and refuses all eight existing copied-source faults. The 4,946-byte mutation
body and complete 24,287-byte original-control prefix remain exact. No arguments
retains the current-checkout check, intended only at the R0753 checkpoint;
later sibling changes deliberately refuse. Fresh ignored receipts pin selected
sources and keep failed checks unqualified even when Git mechanics succeeded.
Neither command compiles Rust, runs PostgreSQL, mutates production source or
qualifies current later code. Fresh native replay requires separately owned
historical build/schema setup. The native observations below remain historical.

## Consumed original result and restoration

Native runner69804 consumes exit101: 68 pass, exactly two intended failures,
zero ignored or filtered. All 66 prior tests pass. The four new cases yield:

| Order | Observed original outcome |
| --- | --- |
| Caller remains eligible | 200; exact replay mutation, cursor and admission/effect timestamps qualify. |
| Caller already retired | 403 before admission; no target change or invented receipt. |
| Request queues at A, then B retires its caller | A still returns200 and applies after B's committed retirement; desired403 assertion fails. |
| Admitted A action holds its effect INSERT, then B retires its caller | B commits while A remains held; desired retirement-wait assertion fails. |

The independent reader qualifies four complete snapshots, the two actual
positive orders and the two exact desired-contract refusals. Twelve declared
mutants of copied readbacks/logs are refused, including payload, admission,
high-water, epoch, actor, receipt, source, premature target state, invented
retired receipt, truncation, unknown name and filtered population. They are
reader controls, not additional native tests. The unchanged R0750 reader also
qualifies its four quarantine readbacks in this complete run. An initial
reader KeyError was corrected against the public ReplayResponse serde
skip-if-None contract: absent reservation_id is optional, with no wire change.

The full command log is 612717 bytes, SHA256
e045b15a26791369d2064aaa0c3b5c7b92185477dc19753456965ad0c3ff3133.
It occurs byte-exactly once in the 613063-byte baseline_pg.log, SHA256
416e7d77d28ee8d7e8ea2f840b595d55c985807cb887256d0bd7fe0e86138c61.
All 507 runtime inputs and three historical producers match their frozen banks.
All eight positively sampled native identities are absent; port57517 refuses
with errno61. The intentional-negative cluster target/pg-tests/run-ggwv2h69
is retained stopped with postmaster.pid absent. This is sampled closure, not an
exhaustive process-history claim. Native handoff consumes exit0.

The normal test include and temporary four-case module are restored/removed
only after preserving the immutable producer and exact source copy. All 506
original inputs then match their frozen bytes; the normal suite contains no
new known-failing controls. Public forward-check of the archived patch succeeds
on the restored original. Production remains unchanged, and the repair is
pending. Custody baseline_verified.json, baseline_reader_controls.json,
baseline_native_closed.json and handoff_restoration.json record these checks
under target/peer_plain_replay_r0753/.

## Compiler diagnostic interpretation and owned follow-up

An owned compiler's one-second native sample observes procedural-macro loading
through dyld mapSegments into __fcntl, with a waiting main thread. Two native
CPU points agree with the existing startup-wait family; they establish neither
an exact blocked file nor the cause of the entire elapsed delay. The required
compiler is allowed to finish. Public LLDB observations detach and corroborate
its original process identity after resume.

Raw stopped registers must not be treated as original syscall arguments. A
private reference child explicitly calls public fcntl with descriptor9 and
F_SETLKW9 against the controller's held, same-inode lock. Its stopped register
snapshot instead reads x0=4/x1=0; the compiler snapshot's0/0 therefore identifies
no blocked descriptor or command. This is a bounded negative argument control,
not an attribution of kernel behavior. The installed SDK's 24-byte flock ABI
and [Python's public fcntl contract](https://docs.python.org/3/library/fcntl.html)
are read-only dependencies; no host policy, cache or foreign repository changes.

The debugger exits0/detaches and the child remains blocked through detach.
After explicit parent unlock the child does not finish within8s. Driver99438
exits1; bounded cleanup reaps debugger0 and child-15. The full reference
lifecycle is **not qualified**. P2 PEER-COLLAB.4.3.2.2.2.3.16.1 owns root cause
and normal-completion repair after the current P1 administrative repairs.
The exact executed three authored programs are now readable canonical inputs
under docs/tasks/artifacts/peer-collab/fcntl_reference_inputs/: controller4052B,
child987B and LLDB reader1934B. Own history contains the generated archive only
at DOC0288; no standalone tracked program existed, so unique authored payload was
preserved before dropping derived framing. The source-only
fcntl_reference_recipe.py reconstructs all7830 patch bytes (SHA256
2751162e6a0b477166f2a9286b515688fa943a3c6b39d0bf9e175cb235b1b5a7),
parses all three ASTs and verifies six complete public Git source states without
reading the old archive or executing another probe. It checks eight unchanged
producer fingerprints, including the output helper's loaded source-review module,
requires fresh ignored target output/receipt and retains failure
unqualified. Original failed lifecycle and all earlier observations remain
unchanged under target/peer_plain_replay_r0753/. The generated archive is removed
and ignored under GENERATED-ARTIFACTS.3.2.3.5.2; all three unique authored inputs
remain committed. Actual source recipe passes with permanent absence, exact7830
bytes, three ASTs/six Git states and eight-file provenance. Current commands are in
docs/tasks/artifacts/peer-collab/README.md; native completion remains .16.1.

## Resume contract

This section records the historical DOC-0288 handoff. The current state above
and R0753 qualification below record the subsequent explicit PNT resume.

The director requested stopping at the next handoff-ready checkpoint on
2026-10-22. DOC-0288 closes this baseline archive checkpoint, then PNT pauses
until explicit resume. R0753's pending repair leaf retains the original4946B
body, four assertions, intended Shared-mode controls and fresh qualification
requirements. A fresh session can start from the committed source, producer
and this record; custody-only candidate drafts are optional and unqualified.
Longer adjacent confirmation remains a separate later leaf. No repair,
performance improvement or project-completion claim follows from this checkpoint.

## R0753 retained repair: focused PostgreSQL qualification (2026-10-23)

The director's full-PNT instruction resumes the paused baseline checkpoint.
The plain writer now uses the existing principal-routing and retained-guard
engine, holding target and distinct caller identity/retirement scopes Shared
through the final commit. A fresh route/liveness check precedes admission.
Changed bindings map through private PlainReplayError to typed409; retirement
maps to403 without an invented admission receipt. Transaction storage/deadline/
unconfirmed-commit errors retain their existing mapping. Routing and final
execution consume one15s operation budget; the Human direct Shared path remains.
The original4946B post-guard body and24287B four-case control prefix are exact.
Sibling writers and shared helpers remain unchanged.

Native session72528 consumes0:73 pass, zero failures/ignores/filters. Every old66
name passes, as do all four original plain-replay cases and the three additional
Human/same-tenant-role/foreign-caller Shared controls. Queued retirement-first
now refuses403 with unchanged target and no admission/effect/receipt. An earlier
admitted replay holds the actual foreign retirement guard until its effect
commits. The independent tracked reader qualifies all four complete bounded
snapshots, with exact source authority, epoch, cursor high-water, allowed
mutation fields and coupled admission/effect/response times. Its actual original
native counterpart still yields the two intended reader refusals. The same
reader's baseline12 copied-reader controls are source-identical historical
evidence, not additional native tests in this run.

The preserved reader is docs/tasks/artifacts/peer-collab/plain_replay_readbacks.py.
The plain-repaired source profile now regenerates this checkpoint's exact73-name,
5499-byte population under target; the derived catalog is untracked/ignored.
Its fresh paired receipt verifies13 current producer sources, named R0753
membership, original all-pass rule, full data identity and canonical self bytes.
The documented reader verifies that receipt and its own unchanged source hash
before parsing raw output. Actual catalog-absent production and retained-reader
commands pass; damaged data/self receipts refuse. These source/input and retained
readback checks establish no new native run or full current bank/closure signoff.
Invocation and limits are in that directory's README.md.
The three Shared cases retain their native assertions; the independent snapshot
reader covers the original four lifetime cases.

The companion plain_replay_source_identity.py independently verifies the narrow
preservation boundaries against DOC0288. Its maintained archive-free invocation
above rechecks the named DOC0288/R0753 own-source pair, including original4946B
body, sibling code, HTTP source outside the new error mapping, existing exports,
ordinary test source and24287B original prefix. All eight copied-source faults
refuse. Those are source-checker controls, not new PostgreSQL tests or a claim
about later sibling repairs. The originally qualified R0753 checker invocation
and its four archive-based Git operations remain historical at
target/peer_plain_replay_r0753/repair/source_identity_final.log (actual exit0).
Current receipts instead retain six regenerated-source operations and explicit
source/producer pins, with no old patch-blob dependency.

The complete command log is 616751 bytes, SHA256c55ab919464cb54549368200fc15898b12f32dbdcf32be42c04da4f699be8b38. It occurs exactly once in the 617079-byte outer log, SHA256e7a50d22dbb5accdee2c214d5f8e056eaaa4c5341f4c4b50c7b0a8022eea8e42. All507 source/control inputs and three historical producers remain exact. Native collector14988 consumes0 and retains34 sampled identities; all are absent, port50848 refuses61 and the successful cluster target/pg-tests/run-kwz6thf0 is removed. This is sampled closure, not an exhaustive process-history claim.

Strict `python3 -B scripts/project_env.py cargo clippy --locked -p reasonbraid-server --all-targets -- -D warnings`
consumes0 (session59963). The library command with --locked/-p reasonbraid-server/--lib
consumes0 (session75717):293 pass, four unchanged default ignores; all297 named
outcomes equal R0750's retained fixed_library.log. Formatting passes. Final507
runtime inputs agree with the independent source checker, which consumes0 and
refuses all eight copied-source controls. An additional historical check first
compared the wrong manifest field shape; corrected hash-field checks and direct
Git bytes agree for all three producers (historical_source_check.json).
Native own-process and known repository-file visibility both pass; all declared
retained sampled identities are absent and the public handoff census consumes0.
Full closure/source/library records are in final_native_closure.json and
final_source_and_library.json. The focused component closes; broader adjacent
confirmation belongs to the later .2.2 leaf. The
reproduced handoff-census visibility defect is owned by P1 .28, after this
component commit and before adjacent confirmation; current closure uses native
process inspection with a known-present visibility control. Full custody:
target/peer_plain_replay_r0753/repair/. The original baseline remains immutable.

## DOC-0292 — adjacent confirmation (2026-10-23)

From clean62c746a6, the existing public wrapper runs node_enrollment,
node_channel, node_replacement, retirement, authority, authority_transaction,
command_api, command_ordering and mcp_write, with RB_DEMO=0. Native driver
session2495 consumes0; its public child also returns0 and the descriptor
collector reports no diagnostic error. The nine terminal populations are
26/60/2/34/22/16/46/7/7:220 passes, zero failures/ignores/filters. Every
per-suite name and outcome equals the retained R0750 population, rather than
only agreeing on totals. Each of the nine complete raw descriptor captures
occurs exactly once in the146415B outer log, SHA256
`961d9a4d75a6bc75851951f25fefcc05cd0e5063dfbfb4237e81ee6f9f7c7bf9`.

All507 recorded own source/build/schema/test/runtime inputs and three
historical producers match the focused R0753 bank before and after execution.
Strict all-target lint, library293/four unchanged default ignores and format
results carry on those unchanged inputs; they are not rerun or counted as new
native tests. The focused73 remain their separate invocation. The tracked
reader reconsumes its exact616751B raw and all four bounded snapshots pass.
Its native summary is a tuple: an initial diagnostic compared it to a JSON-
style list; source inspection corrected the caller's normalization, without
changing the reader or its desired-state assertions.

Before completion, a verifier invocation refuses the unfinished live gate under
a hypothetical exit0. After the tuple normalization correction, one healthy
copied historical-output fixture and six declared synthetic
faults qualify its parser: same-count changed name, truncated summary, filtered
summary, failed public child, missing raw descriptor and changed source pin.
These are parser controls, not additional runtime results. The final verifier
accepts the consumed native result and unchanged source bank.

Native closure confirms569 sampled identities absent, including observer
children; this is not a count of test workers or an exhaustive process history.
The observer's own ps row and a known repository descriptor are visible with
successful tool statuses. Port56546 refuses61 and the public runner removed
target/pg-tests/run-hxu4d7k3. No retained final stopped receipt is claimed.
The public handoff checker correctly reports1 during execution (10 owned
processes) and0 after closure. The bounded sampler used during the initial
compiler wait times out at45s while processing symbols; only its owned group
is stopped/reaped, and a native signal0 probe confirms that group absent.
It establishes no wait-stack or blocked-file cause; P2 .16 retains that work.

Complete local custody is target/peer_plain_replay_r0753/adjacent/: inputs.json,
driver_tool_result.json, result.json, verified.json, native_closed.json,
diagnostic_identity.json, reader_controls.json and full raw/outer/native logs.
The original baseline and retained producers remain unchanged. The plain
replay parent closes after book/live/task synchronization and per-leaf commit;
possible-duplicate replay, prune and adjudication keep their separate owners.
No provider dispatch, journal, billing, global caller-lifetime or phase/gate
promotion follows from this bounded qualification.
