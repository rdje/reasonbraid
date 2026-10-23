# LIVE_STATUS.md — authoritative live progress tracker

## Current status

This table records current qualification and its remaining limits. Historical
phase exits and the corrective review's closure are dated milestones; current
qualification remains bounded by the scope and restrictions stated here and in
the book. Moving work is derived rather than copied into this table.
**Open work**: `python3 -B scripts/census_open_leaves.py` — the corrective tree's
open leaves by bug-bar class, then every other tree's open leaves.
**Where the build differs from the frozen plan**, and the limit each deferral
leaves: the book's [qualification review](docs/book/src/qualification-review.md).
**What each repair changed**: the dated entries below. The corrective review
closed at its bug bar on 2026-09-29; subsequent engine work and findings retain
their task-tree owners. Phase-tree completion and current qualification have
separate evidence; each row states its qualification and remaining limits.

| Area | Status | Current evidence and remaining work |
| --- | --- | --- |
| Roadmap and task-tree conversion | Done | `PROGRAM` maps all phases, gates, backlog items, ADRs and demonstrations; `docs/tasks/RB-SEED.md` holds the original census. |
| Claim-verification policy | Done | Local policy matches the director-authorized pgen donor at the startup comparison; subsequent claims still need all three verification legs. |
| Discipline and continuity | In Progress | The corrective review owns local storage, disposable verification, doctrine defects and document containment. `scripts/check_doctrines.sh` enforces every mechanizable doctrine at each commit and in CI, and the ledgers rotate losslessly through Git history. |
| Phase 0 — contracts and experiments | Mostly Done | Historical G0 package and owner signoff retained in `PHASE-0`; the corrective review re-examined its authority, budget and adapter claims. |
| Phase 1 — LAN vertical slice | Mostly Done | Historical demonstration retained in `PHASE-1`, and the web console carries a real-browser control; the corrective review re-examined its authority and demonstration claims. |
| Phase 2 — identity, delivery and recovery | Mostly Done | Historical machinery retained in `PHASE-2`; the corrective review re-examined revocation, fencing, budget and recovery. No trace sink exists (telemetry stays in the process until a non-loopback deployment), and a restore returns the last backup: there is no point-in-time recovery. The qualification review states both limits. |
| Phase 3 — directory and recruitment | Mostly Done | Historical machinery retained in `PHASE-3`; the corrective review re-examined tenant visibility, recruitment and automatic initiation. Churn, partition and at-scale storm tests and a relevance evaluation are not built; the qualification review states the limit and what reopens it. |
| Phase 4 — resources and evidence | Mostly Done | Historical G4 record retained in `PHASE-4`; the corrective review re-examined acquisition isolation, evidence integrity and retention. |
| Phase 5 — deliberation and evaluation | Mostly Done | Historical G5 subtraction gate withdrew the quality-lift claim; the corrective review re-examined workflow and evaluation. |
| Phase 6 — governance | Mostly Done | Historical G3 machinery exit retained; binding use remains gated; the corrective review re-examined policy, publication and deployment. |
| Phase 7 — Internet qualification | Mostly Done | Hardening machinery exists; G6/G7 Internet exposure remains NOT MET. The director greenlit Internet exposure over HTTPS with OAuth on 2026-09-25, security first; owner-only first (the director and their own agents), gated by our own evidence; opening to anyone else still needs an independent threat-model review and penetration test (`docs/runbooks/external-security-review.md`). External threat-model, injection and penetration-test evidence remain required. |
| Phase 8 — federation and interoperability | Mostly Done | Work is handed to a node only over an open route from the site's home region to the region its host is placed in. A tenant can be exported as a signed bundle, verified offline, and imported by another site that trusts the exporter, every refusal audited. Leaving a site follows a runbook whose round trip is tested. The protocol and the node channel serve one version back, a release can be rolled back, the check that qualifies an adapter reports only what it ran, and an agent node written in Python from the published description alone answers a thread against a live server. G8 was met on 2026-10-02 on the local guard of record, every line within a stated limit; the remote run follows at the next push and the director has not yet signed it. The engine comes before clients and chat (`docs/decisions/2026-09-29_engine-correctness-before-clients-and-chat.md`). |
| Phase 9 — stable release | Not Started | G9 requires sustained operational evidence and the outstanding release decisions. |
| Corrective review | Done | Ended 2026-09-29 at its bug bar (`REASONBRAID-DOC-0162`): every leaf in a blocking class (cross-tenant; integrity of state, money, evidence or publication; a false claim; a gate that lies) closed with reproducible evidence, every deferred leaf with a readable trigger and a limit the qualification review states, the qualification review reconciled with measured behaviour, and the full CI checkpoint green on a pushed commit. Deferred items keep their owners and triggers. |

## 2026-10-23 — Plain replay adjacent qualification completes (`PEER-COLLAB.4.3.2.2.2.3.20.6.4.2.2`)

`REASONBRAID-DOC-0292` consumes native driver2495 exit0 and the public
nine-suite runner exit0. Node enrollment/channel/replacement, retirement,
authority/transaction, command API/ordering and MCP write pass
26/60/2/34/22/16/46/7/7:220 tests, zero failures/ignores/filters. Each per-suite
name and outcome equals the prior population. All nine complete descriptor
captures occur once in the146415B outer log, pinned in verified.json.

All507 recorded own source/build/runtime inputs and three historical producers
remain exact. Focused R0753's separate73 and four bounded readbacks reconsume;
strict all-target lint, library293/four unchanged default ignores and formatting
carry on unchanged inputs. These are separate native invocations, not one
293-test command. The final parser accepts copied historical output and refuses
six deliberate synthetic faults; these controls add no native test outcomes.

Native closure verifies569 sampled identities absent, including observer
children, known-present ps/file visibility, port56546 refusing61 and successful
cluster removal. No exhaustive process history or retained final stopped receipt
is claimed. Public handoff correctly reports1 while running and0 after closure.
The bounded compiler sampler timed out during symbol processing and was reaped;
its group is independently absent, with no wait-stack/root-cause qualification.
Existing P2 .16 retains build-cost work. The initial tuple/list diagnostic caller
normalization is corrected without changing the tracked readback reader.

Canonical/INDEX, artifact methods, book and task/pointer agree; the original
baseline stays immutable. No code change or broader provider/journal/billing/
caller-lifetime promotion. All14 status values and G6/G7/G8 rows remain exact.
Custody: target/peer_plain_replay_r0753/adjacent/. The plain replay parent closes;
next P1 possible-duplicate replay .20.6.4.3 only after clean per-leaf commit.

## 2026-10-23 — Retirement overview separates mechanisms from qualification (`PEER-COLLAB.4.3.2.2.2.3.31`)

`REASONBRAID-DOC-0291` corrects the second participation row in the book's
roadmap overview. Permanent agent retirement, fresh HTTP refusals, pending
work quarantine, successful thread cleanup and sender-visible retired state
are implemented. The row now places those mechanisms in What works today,
while keeping remaining queued-write/caller-lifetime qualification and the
retired-person deferral in What is missing. The introduction matches that
split; a short paragraph explains separate commits, incomplete cleanup and
eligible retry without promising atomic settlement or all-write safety.

The source and controlling records were checked. Row blame is072020197, the
very R0677 settlement commit; fresh refusals already landed at8be25869.
DOC0258 at86553c77 updated detailed retirement/glossary/index while leaving
that overview wording. R0743's restricted consequence and its historical
qualification remain the source of the cleanup contract; DOC0291 runs no new
PostgreSQL qualification. The answerable R0743 record gains this mapping.

Independent checks preserve every other table row, all pinned production and
retirement-control sources, the detailed authority chapter and all14 live
status values/G6/G7/G8 rows. Focused book/build/pages/renderer/spelling/links
checks pass. No production behavior, roadmap target or qualification status
changes. Custody: target/retirement_overview_doc0291/. Next the separately owned
adjacent replay confirmation .20.6.4.2.2 after clean per-leaf commit.

## 2026-10-23 — Plan/status detection derives registered roots (`PEER-COLLAB.4.3.2.2.2.3.32`)

`REASONBRAID-REPAIR-0755` replaces the detector's fixed prefix list with the
staged Active Task Trees registry, read through the shared row parser. The
exact original public CLI accepted the current peer frontier, refused an
older-tree frontier and admitted a version control (0/1/0). Independent
registry/file inventories agree on 18 roots; six were outside the original
branches. The scoped current-document census found one historical leaf
citation: the original census in the first status row.

Prior SIGNOFF-REPAIR.11.44 kept that fact as standing and true, without a
historical-root exemption. Its stable docs/tasks/RB-SEED.md pointer preserves
the fact and original owner; numbered history remains legal in dated records.
All 14 status values, complete G6/G7/G8 rows and prior dated entries remain
exact. The book documents staged registry coverage and corrects its remaining
obsolete pre-closure phrase. No roadmap target or product behavior changes.

Nine public-CLI tests pass, including every registered root on each of the
three surfaces, the original examples, staged-only new membership, registry
refusals, history scope and staged precedence. The exact original source
produces 27 intended assertion failures, no errors. Alternate indexes stay on
the repository volume; no nested Git repository is created, and the real index
is byte-checked. Canonical promotion:
docs/decisions/2026-10-23_plan-status-detection-misses-the-current-tree.md.
Custody: target/plan_status_r0755/. Next .31, then adjacent replay confirmation;
per-leaf commit and clean native boundary precede selection. Qualification
values and G6/G7/G8 limits remain unchanged.

## 2026-10-23 — Status framing follows the recorded review closure (`PEER-COLLAB.4.3.2.2.2.3.30`)

`REASONBRAID-DOC-0290` removes the status preamble's obsolete pre-closure
explanation. The corrective review met its bug bar on2026-09-29; subsequent
engine work and new findings retain their owners. Seven phase-row references
to that review use past tense. All14 area/status pairs remain unchanged, as do
the complete G6/G7/G8 rows. No phase or release qualification is promoted.
The book explains the same historical-milestone/current-qualification distinction.
The saved baseline equals the committed c898f6e8 source; dated entries remain
unchanged apart from this new record.

Two documentation checks create owned follow-ups. P2 .31 reconciles the
retirement overview's Missing cell with completed refusal/settlement mechanisms
while retaining genuine qualification gaps. The actual plan/status detector
rejects an old moving-root sentence but misses an equivalent live PEER-COLLAB
reference; P1 .32 owns the pure-detector gap, public staged-CLI reproduction and
canonical-root/historical-citation adjudication. Its new answerable record is
docs/decisions/2026-10-23_plan-status-detection-misses-the-current-tree.md.

No tracked code change. The live qualification values and gate states are
unchanged; only their temporal framing is corrected. Custody:
target/status_framing_doc0290/. Next P1 .32, then .31 and adjacent replay
.20.6.4.2.2. PNT continues after the per-leaf commit.

## 2026-10-23 — Due guarded artifact cleanup (`PEER-COLLAB.4.3.2.2.2.3.29`)

`REASONBRAID-DOC-0289` completes the standing daily cleanup. Public native
censuses find299 retained clusters:256 reduced and43 whole cited; zero eligible
for retirement and zero fixtures reducible. The guarded act consumes0 and
removes0 paths/0 bytes. Independent frozen/residue device/inode/receipt/file-
count/byte banks agree for every cluster; the main and owned-worktree reach
contains no strays within its declared depth2. Five additional retained clusters
since the prior sweep are cited evidence, not unowned leftovers.

All six publisher/guest input hashes and FIFO0600 metadata remain exact; FIFO
contents are never read. Independent rg/scandir cache inventories agree on
10,510 .bin components/62,894,028,318 logical bytes, all kept; no .log appears
in the checked cache roots. The2,607 top-level logs are kept without a qualified
standalone-log disposition. No compiler-cache purge, manual cluster/log removal,
foreign-repository write or physical-space-recovery claim is made.

The latest-only cleanup record is overwritten; book/live/task/pointer agree.
No tracked code or Rust change. The permanent status snapshot and G6/G7/G8 are unchanged.
Custody: target/cleanup_2026-10-23/. Next .30 reconciles the stale status preamble,
then adjacent replay .20.6.4.2.2 resumes. PNT continues.

## 2026-10-23 — Handoff refuses unavailable inspection (`PEER-COLLAB.4.3.2.2.2.3.28`)

`REASONBRAID-REPAIR-0754` makes failed or unusable process/open-file observations
return3 UNVERIFIED instead of a false clean handoff. Successful command status,
the checker's own process row and a known read-only repository descriptor are
required before classification. The original classifier/helpers remain exact;
the new descriptor cannot leak into idle self-test probes. Failed self-test
inspection still reaps its owned children. Complete help now includes usage
and the0/1/2/3 exit contract, which the old fixed-line excerpt omitted.

Twelve focused Python methods pass/zero skips. The same final corpus on exact
original source intentionally fails10, retaining two healthy positives. Native
clear/self-test/known-holder/after-reap qualify0/0/1/0; actual process/file
visibility is positive. Restricted execution returns3 while the same owned
holder PID/start is independently present before and after. The holder exits0;
the final native producer consumes0, with complete output and source pins.

A prototype controller overcompared full ps command text; the Python command
path changed while PID/start matched. That controller's45s window expired,
driver1/holder0 were consumed and evidence retained. A fresh corrected pair
qualifies on the final source; no host cause or exhaustive-history claim is made.
Tracked controls/producer, canonical method, book and task records agree.
Canonical: docs/decisions/2026-10-22_handoff-census-requires-process-visibility.md.
Custody: target/handoff_visibility_r0754/. No Rust/product change; R0753's
qualification remains on unchanged server code. The permanent status snapshot
and G6/G7/G8 are unchanged. Next: due guarded cleanup .29, then status framing
.30 and adjacent replay confirmation .20.6.4.2.2. PNT continues.

## 2026-10-23 — Plain replay caller coordination qualified (`PEER-COLLAB.4.3.2.2.2.3.20.6.4.2.1.2`)

`REASONBRAID-REPAIR-0753` resumes full PNT after DOC-0288. Plain replay now
retains Shared guards for the target and its calling role's distinct enrollment
and retirement scopes. It rechecks bindings and retirement before admission,
within one total15s budget. A retired caller receives typed403 without an
invented receipt; changed bindings produce typed409. Human callers preserve
their direct Shared path. The original4946B replay body, sibling writers and
four original baseline cases remain byte-exact; three Shared compatibility
controls are added.

The unfiltered native effects run consumes0:73 pass, zero failed/ignored/
filtered. All66 prior tests and seven plain-replay controls pass. Four complete
independently checked readbacks qualify both caller-lifetime orders. The exact
original baseline still yields its two intended reader refusals;12 copied-
reader controls remain historical evidence. The tracked Git source checker
reconstructs the original producer through public Git in repository-local
scratch, verifies preservation and restoration, and refuses all eight declared
copied-source mutants. Those are source controls, not extra native tests.

Full616751B raw occurs once in617079B outer; all507 runtime source/control
inputs and three historical producers remain exact. Collector14988 consumes0;
all34 sampled PG identities are absent, port50848 refuses61 and the successful
cluster is removed. Strict server all-target clippy with -D warnings consumes0;
the library run consumes0/293pass/four unchanged ignores, matching all297 prior
named outcomes. Formatting passes. Native process/open-file visibility controls
and the final public handoff census pass. This closes the focused component;
adjacent confirmation remains separate. Full custody:
target/peer_plain_replay_r0753/repair/.

A paired native/restricted census reproduces a handoff false-green when process
inspection is denied. P1 .28 owns the explicit unavailable-census repair after
this component commit, before adjacent confirmation; current closure requires
native visibility with a known-present control. Due cleanup .29 follows it.
Canonical records: docs/decisions/2026-10-22_plain-replay-retains-its-callers-coordination.md
and docs/decisions/2026-10-22_handoff-census-requires-process-visibility.md.
The permanent live-status snapshot and G6/G7/G8 are unchanged. PNT continues.

## 2026-10-22 — Plain replay baseline checkpoint and requested pause (`PEER-COLLAB.4.3.2.2.2.3.20.6.4.2.1.1`)

`REASONBRAID-DOC-0288` qualifies the narrower original plain replay baseline:
68 pass/exactly two intended race failures, zero ignored/filtered; all66 prior
tests pass. Queued replay still applies after its foreign caller retires, and
an earlier admitted replay fails to hold that caller's retirement until commit.
The live/fresh-retired orders pass. Four structured readbacks,12 declared
copied-reader mutants, source507/history3 and complete raw-once checks qualify.
The immutable25774B original producer is archived. All506 original inputs are
restored byte-exact, including the ordinary test include; the temporary known-
failing module is removed from the ordinary suite. Production is unchanged.

Native runner69804 consumes101. All eight sampled native identities are absent,
port57517 refuses61 and target/pg-tests/run-ggwv2h69 remains stopped with no
postmaster.pid. No exhaustive process-history claim follows. The exact private
fcntl reference producer is also archived: known9/9 call inputs yield raw
stopped4/0, falsifying original-argument attribution from those registers.
Driver99438 consumes1; debugger0/child-15 are reaped. Normal completion after
unlock remains unqualified and owned by P2 .16.1. No blocked compiler file or
host-policy fix is claimed.

The director requested stopping at the next handoff-ready checkpoint. This
baseline checkpoint closes before any production candidate is applied; PNT
pauses until explicit resume. Pending .20.6.4.2.1.2 owns R0753's bounded repair
and fresh focused qualification; .2.2 owns later adjacent confirmation.
Book/canonical/live/pointer/frontier agree. The permanent status snapshot and
G6/G7/G8 are unchanged. Canonical:
docs/decisions/2026-10-22_plain-replay-retains-its-callers-coordination.md.
Custody: target/peer_plain_replay_r0753/.

## 2026-10-22 — Scoped preparation qualification complete (`PEER-COLLAB.4.3.2.2.2.3.26.2.3`)

`REASONBRAID-DOC-0287` completes R0752's bounded qualification. After successful
full locked workspace-bin preparation, both named ordinary profiles worker
controls pass with the prepared worker (exit 0), and both intentionally fail at
the required-worker assertion with a configured absent path (exit 101). Each
invocation runs one test and filters 187; this is not a full profiles run.
The proof driver consumes exit 0. Existing worker bytes/mode remain exact after
each case, as do all 506 source/control inputs, 505 native runtime inputs and
three historical producers. Four complete raw logs match retained numbered logs
and occur once in the 3609-byte outer output. No existing binary is moved/deleted.

Native closure: all nine positively sampled identities absent, port56625
refuses61, retained intentional-negative cluster target/pg-tests/run-hv3_d527
stopped with postmaster.pid absent. Native handoff exits 0. The exact driver and
consumed input projection are archived under docs/tasks/artifacts/peer-collab/;
byte/AST equivalence qualifies their named-implementation replay contract.
The earlier complete selected comparison remains 286 exact passing outcomes in
ten unfiltered suites, with four bounded effects readbacks and sampled closure.
No Rust/product or runner-entrypoint behavior changes in this qualification.
The live-status ledger is losslessly rotated through Git; its permanent table
is preserved byte-for-byte.
The first hook attempt terminates with SIGTERM15 before a verdict;
P2 PEER-COLLAB.4.3.2.2.2.3.27 owns unresolved signal attribution after P1 repairs.
Focused stage reproduction passes; the installed hooks remain mandatory.

Canonical: docs/decisions/2026-10-22_scope-pg-preparation-by-qualified-contract.md.
Custody: target/peer_pg_preparation_r0752/. Parents .26.2/.26 close; plain replay
.20.6.4.2 is next after the clean per-leaf commit. The permanent status snapshot
and G6/G7/G8 are unchanged. No timing-saving or exhaustive executable-absence
claim follows from this proof.

## 2026-10-22 — Scoped preparation implementation in qualification (`PEER-COLLAB.4.3.2.2.2.3.26.2.2`)

`REASONBRAID-REPAIR-0752` implements DOC-0286's bounded preparation decision.
Explicit nonempty selections from the reviewed ten server targets use Cargo's
package preparation. Defaults, demonstrations, unqualified or remapped targets,
and selections containing them retain the full locked workspace-bin build.
The wrapper and entire cluster/dispatch/cleanup suffix are unchanged.

Verified component checks: 38 focused controls and five derived script modules
pass. Real-wrapper controls cover 12 selected combinations and 46 fallback
cases. The current isolated-wrapper producer still reproduces all 12 intended
extra-build failures on exact original sources. Wrapper copies use local roots
with quotes, keeping inventory assertions independent of other live gates.
All 505 actual native runtime inputs remain frozen; the component fixture was
refined and qualified separately, preserving its original launch snapshot.

The complete native comparison and collector consume exit 0: all 286 named
outcomes match R0750 across ten unfiltered suites. All ten complete command logs
occur once in the 669771-byte outer log; the controlled worker path stays absent.
The same independently falsified reader qualifies the four effects readbacks.
Native closure: 12 sampled IDs/collector absent, port54501 refuses61, successful
cluster/postmaster.pid absent; native handoff exit 0. Both protected profiles
worker presence/absence cases remain required under DOC-0287/.26.2.3; the parent
is not closed. Custody: target/peer_pg_preparation_r0752/.

Canonical: docs/decisions/2026-10-22_scope-pg-preparation-by-qualified-contract.md.
This follows the director's verified-commit-before-wait rule. No Rust/product
change or timing improvement is claimed. The permanent status snapshot and
G6/G7/G8 are unchanged. Continue qualification after the clean per-leaf commit.

## 2026-10-22 — Scoped preparation contracts and baseline (`PEER-COLLAB.4.3.2.2.2.3.26.2.1`)

`REASONBRAID-DOC-0286` recovers the fixture/public-library launch contracts for
R0750's ten server suites and their retained 286 named results. Cargo's published
integration-test contract and pinned public server-target metadata distinguish
package binary preparation from the extra full workspace build. The protected
profiles/extractor requirement remains explicit.

Sixteen actual unchanged wrapper calls through the ordinary local compiler spy
all request one full locked workspace-bin build and propagate 43. No compiler
or PostgreSQL starts; cluster directory names/inodes remain exact. The capture
and independent verification exit 0, and all 507 frozen own inputs remain exact.
No runner behavior, Rust source or preparation classification changes here.

Canonical: docs/decisions/2026-10-22_scope-pg-preparation-by-qualified-contract.md.
Custody: target/peer_pg_preparation_contracts/. Implementation is bounded to an
explicit subset of the ten suites without demonstration. Defaults and any
selection containing an unqualified suite retain full preparation. The following qualification must bind
native population equivalence and matched worker presence/absence evidence,
complete output/source/artifact custody and native closure. This is a plan and
baseline, not a new native result or a measured timing improvement.
The permanent status snapshot and G6/G7/G8 are unchanged. Continue .26.2.2 only
after this clean per-leaf commit; parent .26.2 stays active through .26.2.3.

## 2026-10-22 — Validate PostgreSQL arguments before preparation (`PEER-COLLAB.4.3.2.2.2.3.26.1`)

`REASONBRAID-REPAIR-0751` makes wrapper help/list and malformed execution
arguments finish before requesting a workspace build or PostgreSQL cluster.
Valid runs still request the full locked workspace-bin build; it now uses the
runner's existing supervised child lifecycle before cluster creation. Direct
Python calls retain their previous unprepared command list. Suite selection,
deduplication, port, demonstration policy and build failure statuses are preserved.

Original exact-wrapper controls: eight tests, seven premature-build failures.
Repaired: 29 focused Python controls pass; all five SCRIPT-CONTROLS modules pass,
including real PostgreSQL lifecycle controls. A real preparation child is reaped
after SIGTERM; the runner returns 130 and restores handlers. The same current
nine wrapper controls against frozen original sources still fail at the same
seven assertions; listing and valid-build controls pass. Compiler spies prevent
expensive builds in metadata/refusal controls.

Exactly two intended wrapper inputs differ from R0750's bank; the remaining
503 inputs and three historical producers are exact. No Rust/product change or
new Rust-suite result. Canonical:
docs/decisions/2026-10-22_validate-pg-arguments-before-preparation.md.
Custody: target/peer_pg_arguments_r0751/. The permanent status snapshot and
G6/G7/G8 are unchanged. Scoped preparation remains separately owned by .26.2;
no timing improvement is claimed for valid runs.

## 2026-10-22 — Quarantine qualification complete (`PEER-COLLAB.4.3.2.2.2.3.20.6.4.1.2`)

`REASONBRAID-DOC-0285` closes the unchanged adjacent gate after implementation
commit 27bf8d45. The native runner and final-log collector both exit 0. All ten
PostgreSQL suites pass: 286 tests (66/26/60/2/34/22/16/46/7/7), zero failed,
ignored or filtered. Each complete command log occurs once in the 671102-byte
outer log; unique named populations agree with their terminal summaries.
The final verifier refuses unfinished evidence before qualifying this actual
completed run. Frozen 505 own inputs/three historical producers remain exact.

The seven quarantine controls and four independently checked readbacks retain
the previously qualified lifetime/guard contracts. Strict all-target Clippy,
library 293 passes/four unchanged ignores and formatting from R0750 remain
valid on identical Rust inputs. No new product or script change in this leaf.
Native closure: 27 sampled IDs (28 observed identity tuples/ten groups) and the
collector absent, port 64355 refuses with errno 61, successful cluster and
postmaster.pid absent; unchanged native handoff check exit 0. This is sampled
identity closure, not an exhaustive historical or transitive compiler census.

Canonical: docs/decisions/2026-10-21_quarantine-retains-its-callers-coordination.md.
Custody: target/peer_quarantine_r0750/. Final book build, renderer (691
headings/zero missing anchors), spelling (42 pages), links, paths and ledger
checks pass. The permanent status snapshot and G6/G7/G8 are unchanged.
Next: preparation .26.1 after this clean qualification boundary, then .26.2
before plain replay. The other four inbox/attempt repairs remain owned.

## 2026-10-22 — Quarantine caller coordination in qualification (`PEER-COLLAB.4.3.2.2.2.3.20.6.4.1`)

`REASONBRAID-REPAIR-0750` completes the verified implementation child; the
parent remains active through its adjacent qualification child DOC-0285. This
checkpoint follows the director's commit-before-wait rule.
Quarantine retains complete target/caller Shared guards through commit, checks
bindings and retirement after waits before admission, and shares one 15-second
budget. Its original mutation/audit body remains byte-exact.

Verified so far: strict all-target Clippy exit 0 with -D warnings; 293 library
passes/four unchanged ignores (all 297 named outcomes match R0749); 66 effects
passes, including all 59 existing and seven quarantine controls. The same
independent reader that refuses both original races qualifies all four repaired
readbacks. Queued retirement refuses 403 without admission/effect/receipt or A
change; earlier quarantine holds actual B retirement behind its commit.
Adjacent PG qualification and final book/lockstep gates remain in flight; this
record does not close the repair. Current command: the owned runner.json.

Custody: target/peer_quarantine_r0750/; active cluster:
target/pg-tests/run-_nelk3_5, port64355. Canonical:
docs/decisions/2026-10-21_quarantine-retains-its-callers-coordination.md.
The permanent status snapshot and G6/G7/G8 are unchanged. The preparation
finding is owned by PEER-COLLAB.4.3.2.2.2.3.26; its two children follow the clean
R0750 boundary before plain replay. No preparation behavior changes in R0750.

## 2026-10-21 — Director pause checkpoint (`PEER-COLLAB.4.3.2.2.2.3.25`)

`REASONBRAID-DOC-0284` records the explicit pause after committed R0749 and
DOC-0283. Wait for the director to resume. Quarantine .20.6.4.1 is pending and
unstarted; no product/source/script or status-table change. Completed evidence
is preserved; the resume pointer and task frontier carry the stop condition.

## 2026-10-21 — Close the owned diagnostic runtime (`PEER-COLLAB.4.3.2.2.2.3.24`)

`REASONBRAID-DOC-0283` closes the idle computer-use kernel left by an earlier
read-only inventory. At clean R0749, native handoff1 positively identified four
owned wrappers/workers. The documented runtime reset returned success; all
four IDs disappeared with no replacement, and the unchanged native census
printed `handoff: OK` (exit 0). No blanket signal or checker exclusion was used.

Source501/history15, R0749 outer/ten command-log pins and the permanent5279-byte
status snapshot remain exact. R0749 Rust evidence is reused; no Rust/source/
script or product change. The book, canonical record, task and resume pointer
record the lifecycle boundary. Custody: target/peer_cua_handoff_2026-10-21/.
Next: quarantine .20.6.4.1 after this clean per-leaf commit; statuses unchanged.

## 2026-10-21 — Node revocation retains caller coordination (`PEER-COLLAB.4.3.2.2.2.3.20.6.3`)

`REASONBRAID-REPAIR-0749` closes both reproduced node-revoke caller-lifetime
races. The writer retains the target Exclusive and each distinct principal
scope Shared through commit, rechecks binding/retirement after waits before
admission, and shares one 15-second budget. Human direct acquisition and
coincident strongest mode remain intact. Private errors preserve canonical
mapping; pre-admission refusals invent no receipt.

Original-source baseline: 54 passes/exactly two desired failures. Repaired:
279 passes in ten unfiltered PostgreSQL suites (59/26/60/2/34/22/16/46/7/7),
strict all-target Clippy exit 0 with -D warnings, 293 library passes/four
unchanged ignores, and formatting exit 0. All 52 original effects names and
seven new controls pass. Independent bounded readbacks show queued retirement
403/no admission/effect/receipt/A change; earlier revocation holds actual B
retirement until A commits. Certificate, count, scope, epoch and timestamp
contracts remain exact. Original 6490-byte revocation/8239-byte token bodies
and 45475-byte inbox suffix are unchanged.

Complete 579555-byte outer/ten exact command replays and final 501-input/
15-producer banks agree. Native closure: 206 observed IDs/174 groups absent,
owned port 54188 refuses with errno 61, successful cluster/postmaster.pid
absent. A diagnostic collector's UTF-8 failure is retained and repaired with
byte-safe decoding; all gate processes and the replacement collector consume0.
Complete transitive compiler identity and full debug-dump inspection are not
claimed. The immutable 23842-byte baseline and ordinary controls are tracked.

Canonical: docs/decisions/2026-10-21_node-revocation-retains-its-callers-coordination.md.
Custody: target/peer_admin_node_revoke_r0749/.
The permanent status snapshot and G6/G7/G8 are unchanged. Next: quarantine,
.20.6.4.1, after the clean per-leaf commit; five inbox/attempt repairs remain.

## 2026-10-21 — Guarded artifact cleanup (`PEER-COLLAB.4.3.2.2.2.3.23`)

`REASONBRAID-DOC-0282` completes the overdue cleanup before resumed PNT work.
The tracked cluster census and native guarded retirement report zero eligible
clusters, zero removals and 294 retained directories. Independent frozen/residue
checks preserve directory identity, receipt hashes, file counts and byte sizes;
256 reduced receipts and 38 whole cited PostgreSQL payloads stay intact.
The fixture census reports zero reducible fixtures. Within its declared depth,
the cluster census finds no strays in the main or owned worktree target roots.
Six publisher/guest pins and owner-only FIFO metadata are unchanged; FIFO contents
were not read. Independent rg/walk censuses agree on 9,753 incremental cache bins
(55,094,112,187 bytes), retained, and no checked log files. Full dataset
qualification is reused from its prior evidence, not rerun.

Custody: `target/cleanup_2026-10-21/`; producers:
`census_pg_test_clusters.py` (dry and `--retire --confirm`) and
`census_retained_fixtures.py`, through `scripts/project_env.py`.
Native process visibility is required: sandbox ps denial was observed, then
native checks consumed. An initial zero-removal sweep overlapped the inventory;
the signoff sweep was repeated after its frozen inventory completed.
Startup reference checks match the adopted README neutral body, claim policy
and recorded containment-guide hash. No product, Rust, policy or status-table
contract changes. Next: node-revoke caller lifetime, .20.6.3.

## 2026-10-09 — Retain token caller coordination (`PEER-COLLAB.4.3.2.2.2.3.20.6.2`)

`REASONBRAID-REPAIR-0748` completes token-only caller coordination. Issuance
retains complete sorted target/principal Shared scopes through commit, rechecks
binding/retirement after waits before admission, and shares one 15-second budget.
Human direct Shared acquisition, canonical errors, the original 8239-byte issuance
body and 54849-byte node-admin sibling suffix remain exact.

Frozen-v2 recovery qualifies 210 PG passes in eight unfiltered suites
(52/26/34/22/16/46/7/7), strict all-target Clippy exit=0 with -D warnings,
293 library passes/four unchanged ignores and formatting exit=0. All 46 original
effect names plus four matched token orders/two compatible Shared controls pass.
Queued retired caller: 403/no admission/effect/receipt; earlier issuance holds
actual B retirement until A commits. Independent bounded readbacks agree.
Complete 462238-byte outer/eight exact command replays are pinned;
72 observed IDs/46 groups absent, own port 51270 refuses with errno 61,
successful workspace/postmaster.pid absent. Original366/frozen367/history14
and original body/suffix rechecked exact. Full debug-dump inspection and
complete transitive compiler identity are not claimed.

V1's strict101/three needless test borrows and both later interrupted launches
remain preserved; recovery changes no frozen source. LIVE rotation38 remains
lossless and its permanent 5279-byte snapshot unchanged; G6/G7/G8 unchanged.
Canonical: docs/decisions/2026-10-06_token-issuance-retains-its-callers-coordination.md.
Custody: target/peer_admin_token_repair_v2_proof.json.
DEV_NOTES rotation34 qualifies the complete 72485-byte dirty input:
12 retired/14 kept, 38708-byte immediate output. The retained 37186-byte
prefix plus the named 8cc39793 Git suffix reconstruct every input byte;
git show/cat-file agree and omission/truncation falsifiers refuse. The
public plan/apply consume0; threshold76000/p90-derived target35270
remain unchanged. Full before/prefix/Git-suffix/immediate-output custody:
target/peer_admin_token_repair_recovery_dev_rotation_proof.json.

Stop after this leaf's committed clean handoff at the director's 2026-10-08
request. Node-revoke .20.6.3 remains pending and is not activated.

## 2026-10-06 — Qualify node administration caller retirement (`PEER-COLLAB.4.3.2.2.2.3.20.6.1`)

`REASONBRAID-REPAIR-0747` qualifies seven node-admin effect kinds/seven writers/
six routes with28 matched public controls. Native2559 consumes101:60 passed,
exactly14 desired race failures,0 warnings/ignores/filters/88.92s. All46 original
names and seven live/seven fresh-retired positives pass. Each queued action
applies200 with its real A admission/effect after real B retirement200; each
earlier admitted action fails to hold B retirement, independently committed
while A's effect INSERT is held. All28 bounded parsed snapshots qualify exact
source/actor/receipt/domain/epoch outcomes,21 applied effects and seven pre-AD403.
Only node revoke changes A epoch; A grant/parent stay exact. Stored target/NULL
work-admission fixtures establish no runnable dispatch/provider/journal/billing.

Original366/candidate367 explicit inputs/13 historical producers stay exact.
Complete676877B outer/676530B command replay retained; summaries/all failure
sections/bounded readbacks inspected. Own stopped101 receipt binds run-4jmuipby/
62605;12 observed IDs/ten groups absent,port refused61/postmaster.pid absent.
V1 compile-only101/missing Arc/private paths is separately rooted/closed and
protected in run-5cr683zr. Candidate fixed through public exports/explicit finite
fixtures without production visibility changes. Raw42615B stays immutable;
published42614B removes one blank context space only. Six archived mechanics0
reconstruct candidate and restore every original; temporary Rust absent.

P1 immediate repairs: .20.6.2 token, .20.6.3 node revoke, .20.6.4.1–.5 each
inbox/attempt verb. No production repair is retained here. Book receipt wording
corrected to confirmed admitted outcomes; pre-AD and unconfirmed errors invent
no header. Book/live/canonical/replay/task sync, focused final gates and clean
per-leaf commit precede .20.6.2. Permanent status/G6/G7/G8 unchanged.
Canonical: docs/decisions/2026-10-06_node-administration-caller-retirement-baseline.md.
Custody: target/peer_node_admin_retirement_proof.json.


## 2026-10-06 — Retain breaker principal coordination (`PEER-COLLAB.4.3.2.2.2.3.20.5.3`)

`REASONBRAID-REPAIR-0746`. Breaker arm/reset now retain complete acting-role
scopes and recheck binding/retirement before admission. Target Exclusive,
foreign principal Shared and strongest coincident scopes preserve Human direct
ordering and one 15-second operation budget. Private BreakerError keeps
pre-admission 403/409 separate from canonical storage/deadline/unconfirmed-commit
responses. The original 7482B postguard body/helper suffix is byte-exact,
including threshold/reset/no-op/effect and unchanged epoch/reason contracts.

All ten new ordinary controls pass, including the eight matched R0744 breaker
cases. Queued retirement-first refuses 403 without receipt/admission/effect;
earlier action holds actual B Exclusive retirement until A commits. Same-tenant
arm/reset Exclusive waits and empty/zero/repeated thresholds/idle-reset audits
also pass. Required PostgreSQL 14316 consumes 0: 192 passed, zero failures,
ignores or filters across eight suites. Strict all-target Clippy 50293 consumes 0
with -D warnings; required-access library 65037 consumes 0/293 passes/four
unchanged default ignores; frozen fmt 88705 consumes 0. The original library
bind-denial101 is preserved, independently rooted and resolved on identical
source/options; all 19 affected tests now pass.

Original 365/revised 366 own inputs and 13 immutable producers remain exact.
Full 419777B outer and all eight raw command replays are preserved; observed
31 native IDs/17 groups are closed, port59828 refuses 61 and the successful
cluster is removed. Book/live/canonical/task records agree; permanent 5279B
status and G6/G7/G8 unchanged. Next .20.6.1 pending after clean per-leaf commit.
Canonical: docs/decisions/2026-10-06_breaker-administration-retains-its-callers-coordination.md.
Custody: target/peer_admin_breaker_repair_proof.json.


## 2026-10-06 — Retain revocation principal coordination (`PEER-COLLAB.4.3.2.2.2.3.20.5.2`)

`REASONBRAID-REPAIR-0745`. Grant/boundary revocation now retains its acting
role's complete principal scopes through commit and rechecks binding/retirement
before admission. Minimal role routing precedes sorted target Exclusive/principal
Shared guards; coincident scopes keep the strongest mode. Human direct Exclusive
acquisition and one budget of 15 seconds remain. Retired/changed-route refusals
carry no fabricated receipt; existing admitted outcomes and uncertain-commit
mapping remain. The post-guard admission/mutation/epoch/token/effect body is
byte-exact against the original source bank.

All ten new ordinary controls and 26 existing administrative-effect controls
pass. Queued retirement-first refuses 403/no admission/no effect; earlier action
holds actual B retirement until A commits. Live/fresh, strongest self-source and
invalid-reason audit controls pass. Required PostgreSQL runner10869 consumes 0:
168 tests passed, zero failures/ignores/filters across seven suites. Strict server
all-target Clippy11260 consumes 0 with -D warnings; library30460 consumes 0 with
293 passes/four unchanged default ignores/zero failures; frozen-source fmt passes.
Original364/revised365 inputs and 13 historical producers are hash-exact. Full
263403-byte outer and all seven command logs are retained; native55 observed PIDs/
15 groups absent, port55596 refused61 and successful cluster removed. Final
handoff passes. Book/live/canonical/task records agree; permanent5279-byte status
and G6/G7/G8 unchanged. Breaker .20.5.3 is next after the clean per-leaf commit.
Canonical: docs/decisions/2026-10-06_revocation-retains-its-administrators-coordination.md.
Custody: target/peer_admin_revocation_repair_proof.json.

Routine changelog rotation77 retires16 records and keeps100. The complete
95132-byte dirty input is frozen before mutation. The retained80334-byte prefix
and14798-byte suffix from named6c69d097 (Git show/cat-file blob identity agree)
independently reconstruct every input byte; truncation/omission falsifiers differ.
Immediate output81861B is captured before later ledger work; the cap is unchanged.
Evidence: target/peer_admin_revocation_repair_proof.json (changelog_rotation).

## 2026-10-06 — Qualify revocation/breaker caller retirement (`PEER-COLLAB.4.3.2.2.2.3.20.5.1`)

`REASONBRAID-REPAIR-0744`. At named fcd25ebf, sixteen public controls qualify
four administrative verbs: grant/boundary revoke and breaker arm/reset. Actual
native101:34 pass/exactly eight desired failures,0 warnings/ignores/filters.
All26 existing controls plus four live/four freshly retired positives pass.
Preliminary router retirement refusal gives fresh403/no receipt; it precedes
handler waits. For each verb, a queued action applies200 after public B caller
retirement200 commits, and an admitted A action held at its effect INSERT fails
to hold B retirement. Committed target/admission/effect/epoch readbacks qualify
both orders, with the selected A grant surviving B retirement. Immediate P1
.20.5.2 revocation/.20.5.3 breaker repairs own all eight; no production repair
or wider caller safety claim. Exact23594B immutable producer,365 frozen inputs/
364 originals/12 prior producers; full185373B outer/185026B command pinned,
actual reverse-check/reverse0 restores all364 original sources. Native10 observed
IDs/8 groups absent,53780 refused61, stopped failure cluster retained.
Book/live/canonical/task qualification aligned; standing5279B status and
G6/G7/G8 unchanged. ROADMAP's stale pending R0743 label corrected.
Canonical: docs/decisions/2026-10-06_revocation-and-breakers-need-their-foreign-administrators-lifetime.md.
Custody: target/peer_admin_revoke_breaker_proof.json.

## 2026-10-06 — Complete restricted retirement cleanup (`PEER-COLLAB.4.3.2.2.2.3.20.4.2.2.2`)

`REASONBRAID-REPAIR-0743`. The owner-accepted cleanup now finishes as a
restricted consequence of the original committed role retirement. Strict stored
admission/effect/grant binding fixes self-retirement and recovery; shared thread
writes retain the original actor and explicit cause without fresh cleanup
admissions. New internal keys preserve every old denied result. Public commands
cannot claim the prefix; pre-upgrade conflicting or noncausal rows fail explicitly
with incomplete cleanup. Post-commit errors retain the real request receipt and
count only fresh acknowledged removals; an eligible administrator retries the
remaining participation. Initial retirement and per-thread commits stay separate.
No broader ordinary-command lifetime claim: .20.9 owns that census.

Verification: actual focused PostgreSQL runner0,142 pass/0fail/0ignore/0filter
(retirement34, authority22, administrative_effects26, command_api46,
command_ordering7, mcp_write7); strict server all-target clippy0 with -D warnings;
library293 pass/4 unchanged default ignores/0fail; fmt0. Original362 inputs,
current364-input repair bank and12 immutable historical producers hash-exact.
Full136403B outer and122171B retirement raw pinned;31 observed owned PIDs/
10 groups absent, port51443 refused61, successful runner removed its cluster.
Custody: target/peer_cleanup_repair_proof.json. Book/live/canonical/task records
aligned; permanent5279B status and G6/G7/G8 unchanged. Next: .20.5.1 revocation/
breaker baseline after this per-leaf commit.
Canonical: docs/decisions/2026-10-06_retirement-cleanup-is-a-restricted-committed-consequence.md.

## 2026-10-06 — Accept restricted retirement cleanup (`PEER-COLLAB.4.3.2.2.2.3.20.4.2.2.1`)

`REASONBRAID-DOC-0281`. The director accepts the recommended Option A of the
committed R0742 proposal: finish cleanup as a restricted consequence of the
committed retirement. Bind original allowed TenantAdmin admission/applied effect,
tenant/role/original actor; use shared thread writes, explicit cause and isolated
internal intent; retain historical keys/results and fresh authority for ordinary
requests. ROADMAP, accepted canonical contracts and book are aligned. Policy
blocker resolved; .20.4.2.2.2 owns implementation and runtime qualification.
No production change or new PG result; original R0741 failures remain historical.
Permanent live status and G6/G7/G8 unchanged.
Canonical: docs/decisions/2026-10-06_retirement-cleanup-needs-an-explicit-authority-contract.md.
Verification: fmt/book generation/check/build/links/docpaths/runway/diff0;
renderer684 headings/zero missing anchors; original362/11 producers and
permanent5279B status exact. No fresh strict/library/PG claim.

## 2026-10-06 — Review retirement cleanup authority (`PEER-COLLAB.4.3.2.2.2.3.20.4.2.1`)

`REASONBRAID-REPAIR-0742`. Documentation-only source review at b856f5ec:
permanent retirement removes the authority that the current later cleanup
commands freshly require. R0741's self-retirement and eligible-Human recovery
failures remain observed, with no production repair claim. Two concrete
contracts are prepared: restricted completion from the committed retirement
proof (recommended), or fresh administrator actions with explicitly pending
cleanup. The owner must choose before P1 .20.4.2.2 implementation. Both options
preserve retired-principal refusal and legacy keys/results; the recommended
proposal binds cleanup to the original applied tenant/role retirement and audit
actor, with no new grant or fabricated admission. Book and canonical proposal
state the decision and its qualification obligations. No Rust changes, provider
calls or new runtime claims. Permanent status and G6/G7/G8 remain unchanged.
Canonical: docs/decisions/2026-10-06_retirement-cleanup-needs-an-explicit-authority-contract.md.

Verification: fmt/book generation/check/build/links/docpaths/diff checks0;
renderer684 headings/zero missing anchors. Original runway1 is remedied by
public LIVE rotation37:29 records retired/38 kept, immediate41825B output;
independent complete54427B dirty reconstruction from b856f5ec and permanent
5279B snapshot exact. No threshold changed. Full source/rotation/check custody:
target/peer_admin_settlement_contract_proof.json.

The entries before those above were rotated into reachable Git history at the
**thirty-ninth rotation** (`SIGNOFF-REPAIR.11.4.1.6`, which owns this ledger’s rotation). The exact predecessor — this file as it
stood at the commit named below, which is the object every retired record was
checked against before this notice was written — is:

```bash
git show 05caca300f2358e09084350963b40be06003f686:LIVE_STATUS.md
```

That snapshot is 51906 bytes and 728 lines, and contains 32 dated
entries; its Git blob is `685f22ded533c691102b465fa21dfee13d66be8b` and its SHA-256 is
`5f864d48b481daccd72425f9988d72aaa3893ad9f4ff930a40caaeaecc3a0b0f`. It carries the thirty-eighth rotation's
notice in turn, and each earlier notice names the one before it, so the chain
walks all the way back. `docs/decisions/2026-09-09_changelog-rotation.md` holds
the first transition's evidence.

⛔ **15 record(s) rotated out, 18 kept, lossless** — every retired heading was retrieved from the
predecessor named above before this notice was written, and every figure in it was re-derived from that object with
`git rev-parse`, `git cat-file` and SHA-256 rather than typed. ⭐ The cut is DERIVED, not chosen: it retires whole
records until the ledger has at least 10 commits of runway at the p90 entry size measured over the last
60 non-rotation commits — because two rotations that stopped at the threshold instead left 344 and 296 bytes and
the first forced another rotation on the very next commit (`SIGNOFF-REPAIR.11.4.1.6`).
