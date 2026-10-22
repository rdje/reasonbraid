# LIVE_STATUS.md — authoritative live progress tracker

## Current status

This table states only what holds until the corrective review closes, so it names no task-tree
leaf (`PLAN-STATES-TARGETS` refuses one): a restated leaf goes false as soon as the leaf moves.
The moving parts are derived. **Open work**: `python3 -B scripts/census_open_leaves.py` — the corrective tree's open leaves by bug-bar class, then every other tree's open leaves.
**Where the build differs from the frozen plan**, and the limit each deferral leaves: the book's
[qualification review](docs/book/src/qualification-review.md). **What each repair changed**: the dated
entries below. Phases 0–6 read *Mostly Done* because each tree is complete and the corrective review
re-examines its claims; they return to *Done* when the review requalifies them.

| Area | Status | Current evidence and remaining work |
| --- | --- | --- |
| Roadmap and task-tree conversion | Done | `PROGRAM` maps all phases, gates, backlog items, ADRs and demonstrations; `RB-SEED.2` holds the original census. |
| Claim-verification policy | Done | Local policy matches the director-authorized pgen donor at the startup comparison; subsequent claims still need all three verification legs. |
| Discipline and continuity | In Progress | The corrective review owns local storage, disposable verification, doctrine defects and document containment. `scripts/check_doctrines.sh` enforces every mechanizable doctrine at each commit and in CI, and the ledgers rotate losslessly through Git history. |
| Phase 0 — contracts and experiments | Mostly Done | Historical G0 package and owner signoff retained in `PHASE-0`; the corrective review re-examines its authority, budget and adapter claims. |
| Phase 1 — LAN vertical slice | Mostly Done | Historical demonstration retained in `PHASE-1`, and the web console carries a real-browser control; the corrective review re-examines its authority and demonstration claims. |
| Phase 2 — identity, delivery and recovery | Mostly Done | Historical machinery retained in `PHASE-2`; the corrective review re-examines revocation, fencing, budget and recovery. No trace sink exists (telemetry stays in the process until a non-loopback deployment), and a restore returns the last backup: there is no point-in-time recovery. The qualification review states both limits. |
| Phase 3 — directory and recruitment | Mostly Done | Historical machinery retained in `PHASE-3`; the corrective review re-examines tenant visibility, recruitment and automatic initiation. Churn, partition and at-scale storm tests and a relevance evaluation are not built; the qualification review states the limit and what reopens it. |
| Phase 4 — resources and evidence | Mostly Done | Historical G4 record retained in `PHASE-4`; the corrective review re-examines acquisition isolation, evidence integrity and retention. |
| Phase 5 — deliberation and evaluation | Mostly Done | Historical G5 subtraction gate withdrew the quality-lift claim; the corrective review re-examines workflow and evaluation. |
| Phase 6 — governance | Mostly Done | Historical G3 machinery exit retained; binding use remains gated; the corrective review re-examines policy, publication and deployment. |
| Phase 7 — Internet qualification | Mostly Done | Hardening machinery exists; G6/G7 Internet exposure remains NOT MET. The director greenlit Internet exposure over HTTPS with OAuth on 2026-09-25, security first; owner-only first (the director and their own agents), gated by our own evidence; opening to anyone else still needs an independent threat-model review and penetration test (`docs/runbooks/external-security-review.md`). External threat-model, injection and penetration-test evidence remain required. |
| Phase 8 — federation and interoperability | Mostly Done | Work is handed to a node only over an open route from the site's home region to the region its host is placed in. A tenant can be exported as a signed bundle, verified offline, and imported by another site that trusts the exporter, every refusal audited. Leaving a site follows a runbook whose round trip is tested. The protocol and the node channel serve one version back, a release can be rolled back, the check that qualifies an adapter reports only what it ran, and an agent node written in Python from the published description alone answers a thread against a live server. G8 was met on 2026-10-02 on the local guard of record, every line within a stated limit; the remote run follows at the next push and the director has not yet signed it. The engine comes before clients and chat (`docs/decisions/2026-09-29_engine-correctness-before-clients-and-chat.md`). |
| Phase 9 — stable release | Not Started | G9 requires sustained operational evidence and the outstanding release decisions. |
| Corrective review | Done | Ended 2026-09-29 at its bug bar (`REASONBRAID-DOC-0162`): every leaf in a blocking class (cross-tenant; integrity of state, money, evidence or publication; a false claim; a gate that lies) closed with reproducible evidence, every deferred leaf with a readable trigger and a limit the qualification review states, the qualification review reconciled with measured behaviour, and the full CI checkpoint green on a pushed commit. Deferred items keep their owners and triggers. |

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

## 2026-10-06 — Qualify post-commit retirement settlement (`PEER-COLLAB.4.3.2.2.2.3.20.4.1`)

`REASONBRAID-REPAIR-0741`. Named55138bf6 original public HTTP invitations/
seats and trusted finite foreign/self TenantAdmin issuance qualify settlement
separately from the repaired administrative act. Focused PG16 pass/exactly
three desired failures,0 warnings/ignores/filters: queued foreign removal
admits after caller retirement, earlier admitted removal retains no foreign
caller fence, and self-retirement removes0. All14 old controls and live/fresh
positives pass. Self's two denied stable keys also defeat eligible-Human409/
no-op recovery; both participant states/keys persist. Full79214B outer/78120B
command pinned first, frozen362 inputs/11 historical producers exact; native
34 IDs/12 groups absent,62854 refused61, stopped cluster preserved. Exact19750B
producer/six isolated mechanics0; actual public reverse-check/reverse0 restore
all362 originals. No production Rust retained. Immediate P1 .20.4.2 owns all
measured ordering/self/recovery failures; no wider command safety claim.
Book/live/canonical qualification replaces broad recovery language. Standing
5279B/16 rows and G6/G7/G8 unchanged. Final fmt/book/pages/links/runway0;
renderer683 headings/zero missing anchors.
Canonical: docs/decisions/2026-10-06_retirement-settlement-re-admits-a-retired-administrator.md.

## 2026-10-06 — Classify admission from scoped call tokens (`PEER-COLLAB.4.3.2.2.2.3.20.10.1`)

`REASONBRAID-REPAIR-0740`. The API-local route census excludes comments,
literals, declarations and following items from call/gate evidence, retaining
namespaces and genuine struct-field calls. At named305dbb50 source,140 route
keys/73 declared mutation verbs remain; four read labels and20 other closure
counts change. Metrics/backups use pool authorize, breakers tenant-admin
inspection, resource inspection identity only. Server behavior is unchanged.
Published5045B original red producer (raw5047B preserved) replays32 tests/20 failed assertions/one error
with six mechanical apply/reverse/reapply commands0. Final ordinary36 pass,
admission SELF18/token SELF17 pass; default token and shared-registry checks0,
registry SELF45/45 and its existing population unchanged. A draft colon-prefix
regression fails one matched control, then all four real site_name edges are
restored; draft28-row totals withdrawn. Full original/final eleven-input banks,
raw results,24-row witnesses and635-file claim census retained. Book/live/
canonical/knowledge guidance corrected, including the unsupported metrics
"no broken caller" restater. Lexical labels qualify no runtime gate, caller
lifetime or guard retention. Standing5279B/16 rows and G6/G7/G8 unchanged.
Staged SCRIPT-CONTROLS rc=0 (one asked module); book/pages/links/docpaths/
runway rc=0, rendered682 headings/zero missing anchors.
Canonical: docs/decisions/2026-10-06_route-gate-labels-require-call-tokens.md.

## 2026-10-06 — Census administrative principal lifetime (`PEER-COLLAB.4.3.2.2.2.3.20.3`)

`REASONBRAID-REPAIR-0739`. Closed17 administrative effect kinds map to15
writer entry points and16 HTTP routes. Independent declaration/constructor sets
match; API-local caller closure maps every entry point. R0738 qualifies role
retirement's administrative commit. Fourteen sibling writers retain target
(and card-origin where applicable) guards without its general caller lifetime
contract; public post-retirement effects remain unqualified. Separate P1
baseline/repair owners .20.4–.20.8 cover settlement, revocation/breaker, node,
profile and federation families; .20.9 owns adjacent direct command/non-effect
census. Same-tenant self-retirement settlement is source-only: own grant is
revoked before later removals re-admit the caller, with no existing seat test.
Scoped Rust comments now state tenant-bound revocations, committed receipt/
no-op audit boundaries and legitimate foreign issuance at the own-tenant
metrics gate. Noncomment source bytes match; executable behavior unchanged.
Initial comment-source strict lint0/27m05 is historical; library130 was
compile-only for necessary middleware comment completion. Final-source strict0/
10m11, library293 pass/four unchanged default ignores/0fail/45.30s, and fmt0.
Frozen362 inputs/ten producers exact; observed lint/library processes closed.
Ancillary sampler consumed143 after required library pass; full driver/native
closure retained, no processed-symbol or compiler-delay cause claim. A reproduced negative
comment falsely credits the unused inspection gate on metrics/backups; exact
classifier repair .20.10.1 is next. Writer inventory uses reviewed callers and
declarations, with no gate-label guarantee. Whole standing5279B/16 rows and G6/G7/G8 unchanged.

## 2026-10-06 — Retain retiring administrator coordination (`PEER-COLLAB.4.3.2.2.2.3.20.2`)

`REASONBRAID-REPAIR-0738`. Role retirement retains target Exclusive and caller
identity/retirement Shared guards, rechecks route and liveness after waits, and
refuses a retired caller before admission. Earlier foreign-admin action holds
its caller retirement writer through commit. Open/close share the minimal
router. Human callers retain their original direct Exclusive writer; the draft
shared-routing regression is repaired without changing its original control.
Six new ordinary retirement controls plus adjacent suites pass309 PostgreSQL
tests across ten suites, zero failures/ignores/filters/compiler warnings.
Frozen362 inputs/ten historical producers and complete129095B raw match;
native run consumed0, observed33 PIDs/18 groups absent,54064 refused61 and
successful cluster removed. Strict all-target lint -D warnings rc=0; library293
pass/four unchanged default ignores, fmt rc=0. Book/pages/links/docpaths and
post-rotation runway checks pass. Dev-notes16-record rotation reconstructs all
74457 original dirty-input bytes through the exact Git predecessor.
Foreign post-commit settlement and writer census remain separately owned by
.20.3; standing5279B/16 rows and G6/G7/G8 unchanged.

## 2026-10-06 — Qualify foreign-administrator retirement races (`PEER-COLLAB.4.3.2.2.2.3.20.1`)

`REASONBRAID-REPAIR-0737`. Trusted public A TenantAdmin issuance to a real
B role reaches live HTTP A retirement with exact grant/boundary admission and
coupled effect. Fresh-retired403 passes. Queued A action instead retires200
after public B retirement; earlier A effect INSERT lets B retirement finish
while held. Actual wait edges and committed during snapshots establish both
defects. Focused retirement:10 pass/exact2 desired failures/zero warnings,
ignores or filters; all eight existing controls pass. Frozen362 inputs/nine
historical producers and full raw match; native jobs consumed101/absent,
50983 refused61, stopped cluster retained. Public replay24086B is exact;
reverse restores361 originals and removes the temporary module. No production
repair or post-commit thread-settlement qualification. P1 .20.2 owns the repair;
.20.3 owns writer/caller census. Standing16 rows/G6/G7/G8 unchanged.

## 2026-10-06 — Refuse unsafe small-ledger rotation (`PEER-COLLAB.4.3.2.2.2.3.21.2`)

`REASONBRAID-REPAIR-0736`. Zero/one dated record now refuses at public
plan/apply boundaries with LEDGER-ROTATION and no write, preserving the newest
entry. Named9ff1a010 baseline:13 tests/10 actual IndexError subcase errors,
11 existing controls pass. Bounded cardinality check and public error handling
qualify13 controls/44 self-controls/SCRIPT-CONTROLS0. Valid small current-status
checks and normal multi-record plans/reconstruction pass. Two source identities
exact before full captures; mocked unit history/project-local scratch, no
external Git writes. Entire5279B standing section and16 rows unchanged;
G6/G7/G8 unchanged. P1 .20.1 public foreign TenantAdmin baseline next.

## 2026-10-06 — Protect permanent live-status content (`PEER-COLLAB.4.3.2.2.2.3.21.1`)

`REASONBRAID-REPAIR-0735`. LIVE_STATUS check/plan/apply refuse a missing,
duplicate or misplaced permanent Current status section/table before history
lookup or any write. Apply revalidates the proposed output and compares the
complete section byte-for-byte. Authoring keeps new dated entries below it.
All11 focused controls and42 self-controls pass; staged SCRIPT-CONTROLS0 asks
and passes test_rotate_changelog.py. The exact54901B misplaced input and39033B
table-losing output each refuse across three public arms, with all bytes
unchanged. Original62ac1f2a tool: embedded-layout control has four expected
failures/zero errors; valid rotation control passes. Histories in isolated unit
rotations are mocked, not a real new Git transition. Actual R0734 predecessor/
relocated/original reconstruction remains its separately qualified evidence.
Thresholds/runway/history rules and other-ledger behavior are preserved;
standing16 rows/G6/G7/G8 unchanged. Small zero/one-record crash .21.2 next,
then privileged foreign TenantAdmin baseline .20.1. No Rust/provider/VM work.

## 2026-10-06 — Retain closing-principal retirement coordination (`PEER-COLLAB.4.3.2.2.2.3.18.2`)

`REASONBRAID-REPAIR-0734`. Close retains the caller's identity/retirement
scopes with the complete strongest sorted guard set and freshly checks liveness
before admissions. Open and close share private minimal routing. An earlier
foreign-principal close holds its retirement writer until commit; a queued close
returns403 after retirement, with no extra admissions or panel. Authorized
scope overflow retains principal coordination through its400 refusal.
Five ordinary matched controls and the additional scope-refusal scenario pass.
Profiles188 plus86 fresh adjacent PG controls pass (274 total), zero failures,
ignores, filters or compiler warnings. Strict all-target server lint consumes0;
library293 pass/four unchanged default ignores, fmt0. Frozen339 inputs and nine
historical producers remain exact; complete raw captures precede interpretation.
All native checks consumed, observed PIDs/groups absent, cluster removed and
61525 refused61; native handoff OK. Book/live/canonical/task records aligned.
Standing14 areas/16 rows and G6/G7/G8 unchanged. P1 `.21.1` first protects
the permanent ledger section; `.20.1` then qualifies the foreign TenantAdmin premise.

## 2026-10-06 — Qualify closing-principal retirement gap (`PEER-COLLAB.4.3.2.2.2.3.18.1`)

`REASONBRAID-REPAIR-0733`. A real B role closes A's call with a trusted public
A invitation grant and one eligible A joiner. Public B retirement finishes
while earlier close waits at its panel INSERT, or queued close waits at A's
guard after middleware; both then close200/one A panel. A grant stays active/
A epoch unchanged; B grant revoked/epoch+1 with allowed applied admin effect.
Live200, minimum409 with both close admissions and fresh-retired403 positives
pass. Corrected actual profiles:186 pass/exact2 desired failures/0 warnings,
ignores or filters; all183 existing controls pass. Full frozen338 inputs/eight
historical producers/raw captures/native teardown consumed101; sources restored
exactly to all337 originals and temporary module removed. Immutable20854B replay
passes public whole-file forward/reverse identity checks. Book narrows retirement
revocations to the retiring tenant and restores actor→tenant open-lock wording.
P1 `.18.2` owns missing principal guard/fresh retirement repair after clean commit.
Standing14 areas/16 rows and G6/G7/G8 unchanged; this is a qualified negative.

## 2026-10-06 — Preserve evidence in daily cleanup (`PEER-COLLAB.4.3.2.2.2.3.19`)

`REASONBRAID-DOC-0280`. Guarded cleanup removes0/0 bytes; frozen manifest and
independent residue match281 directories/device/inode/receipts/counts/bytes.
First dry guard's one eligible cluster belongs to retained pretest evidence;
a direct tracked citation protects it before act. Final guard0 retirable/281
kept, fixture0 reducible/25 PG payloads kept whole, no strays in declared reach.
All10 protected paths, publisher3/guest3 full pins and private FIFO0600 metadata
preserved; prior independent dataset qualification reused, not rerun.
Independent rg/walk census agrees9,717 incremental cache bins/54,628,426,890
bytes kept, no checked logs. Latest record now carries an exact timestamp.
Book/current docs synchronized; focused documentary gates and per-leaf hooks
precede clean handoff, then closing-principal `.3.18`. Standing14 areas/16 rows
and G6/G7/G8 unchanged; no Rust/product qualification claim.

## 2026-10-06 — Serialize global actor and tenant caps (`PEER-COLLAB.4.3.2.2.2.3.14.4.2`)

`REASONBRAID-REPAIR-0732`. Open retains complete Shared authority guards,
then serializes the canonical global actor before the target tenant. Counts
remain actor4/tenant8. The qualified A/B race now returns200/429 and leaves
four global calls; its second backend waits on the first actor lock. Different
actors in different tenants both reach held INSERTs and succeed200/200.
Four ordinary actor-cap controls pass, with exact stored refusal fields.
All183 profiles and86 freshly executed adjacent PG controls pass (269 total),
zero failures, ignores, filters or compiler warnings. Strict all-target server
lint consumes0; library293 pass/four declared default ignores/0filtered/
0warnings (44.40s runtime).
Frozen337 scoped inputs/eight immutable historical producers and full raw
logs match; native PG job consumed0, cluster removed and scoped processes/
53945 endpoint absent. Book and canonical records distinguish current repair
from the preserved R0731 negative. Next P1 owner is closing-principal `.3.18`.
Final book/pages/paths/links/runway0; staged admission140/73 rows exact HEAD,
open guarded; shared/read/fixture censuses0. Commit hooks follow before handoff.
Standing14 areas/16 rows and G6/G7/G8 unchanged; no live provider accounting claim.

## 2026-10-05 — Qualify global actor-cap escape (`PEER-COLLAB.4.3.2.2.2.3.14.4.1`)

`REASONBRAID-REPAIR-0731`. Trusted public B grant for enrolled A human reaches
actual A/B opens with one stable actor. Distinct held INSERTs both return200
from3 global calls:5 calls/5 offers/5 allowed invitations/0 denials/0 refusals
under cap4. Sequential fifth429 and distinct-actor allowances pass;181 PG
passes/exact1 desired failure/zero warnings, ignores or filters. Full raw/frozen334
inputs/seven producers/native absence consumed; all332 original sources restored.
Immutable12319B replay reconstructs exact fixture/base via public forward/reverse.
Relevant global-count/tenant-lock history and one-enrollment premise audited.
Immediate P1 .14.4.2 repair next; no untrusted HTTP grant-issuance or live attack
claim. Book/current records aligned; book/pages/links/paths/fmt/runway0 consumed.
Commit hooks follow before handoff.
Standing14 areas/16 rows and G6/G7/G8 unchanged.


## 2026-10-05 — Complete open coordination qualified (`PEER-COLLAB.4.3.2.2.2.3.14.3.2.2`)

`REASONBRAID-REPAIR-0730`. Complete sorted guards before domain locks, fresh
principal/invitation/own projection/audience/directory policy and atomic
admission/effects/refusals. Eight scopes/current potential partner routing,
explicit409 and hidden-target precedence qualified; no silent fan-out loss.
Final179 profiles/zero warnings and 86 adjacent PG controls (265 qualified total), explicitly reused after fixture-only unification with exact production/eight-target source and dependency proof, strict server lint0/
library293 pass/four declared default ignores/census0; fmt/book/docs0; staged admission census0:140 routes/73 mutating, only open gate advances pool→guarded; complete raw/frozen332 declared/six historical
producers/native teardown consumed. Non-superuser RLS fixture qualifies open
claim/reset, not production profile deployment. Draft scope-clock failure
reproduced/corrected. P1 .14.4 global cap then .3.18 closing principal remain;
P2 .16 owns native diagnostic root. No category/G6/G7/G8 promotion.

New-open canonical identities qualified; legacy stored aliases remain owned by
P2 .14.5 after the P1 repairs and before live rollout.


## 2026-10-05 — Complete open design chosen (`PEER-COLLAB.4.3.2.2.2.3.14.3.2.1`)

`REASONBRAID-REPAIR-0729`. Guarded A potential-directory ID discovery then
complete sorted target/principal/partner guards/recheck share15s budget; fresh
admission/retirement/own thread/audience/directory time and atomic effect/refusal
records, authorized scope9 refusal/uncovered409, no silent fan-out loss. Current
potential partners count; inactive history does not exhaust the bound forever.
Production unchanged; ordinary runtime matrix owned by complete .14.3.2.2.
Qualified324 inputs/six producers retained. No category/G6/G7/G8 promotion.

## 2026-10-05 — Qualified foreign-role retirement gap (`PEER-COLLAB.4.3.2.2.2.3.14.3.1`)

`REASONBRAID-REPAIR-0728`. Trusted public A grant for real B role survives public
B retirement. Earlier/queued A opens resume200/call1/local offer1; live/fresh403
positives and all124 existing pass:126 PG passes/exact two desired failures/
0ignored/0filtered. Complete logs archived first,370 pins match/original369/
qualified324 restored; exact20057B producer verified, stopped native evidence/
processes absent/62868 refused61. Complete P1 open integration .14.3.2 next,
then cap .14.4 and separately owned source-only close-principal concern .3.18.
No production/standing-category/G6/G7/G8 promotion or HTTP issuance claim.

The entries before those above were rotated into reachable Git history at the
**thirty-eighth rotation** (`PEER-COLLAB.4.3.2.2.2.3.20.6.2`, which owns this ledger’s rotation). The exact predecessor — this file as it
stood at the commit named below, which is the object every retired record was
checked against before this notice was written — is:

```bash
git show 8cc3979378f7a32db5eed228ec7ac71ba6a5c161:LIVE_STATUS.md
```

That snapshot is 52883 bytes and 741 lines, and contains 44 dated
entries; its Git blob is `00bf547e55bbea818433b0da40f9d015d37efa28` and its SHA-256 is
`6aaadaad7cb8a2539ac984e9335d4f67ba977132e8f59311591a37d03af5919f`. It carries the thirty-seventh rotation's
notice in turn, and each earlier notice names the one before it, so the chain
walks all the way back. `docs/decisions/2026-09-09_changelog-rotation.md` holds
the first transition's evidence.

⛔ **22 record(s) rotated out, 23 kept, lossless** — every retired heading was retrieved from the
predecessor named above before this notice was written, and every figure in it was re-derived from that object with
`git rev-parse`, `git cat-file` and SHA-256 rather than typed. ⭐ The cut is DERIVED, not chosen: it retires whole
records until the ledger has at least 10 commits of runway at the p90 entry size measured over the last
60 non-rotation commits — because two rotations that stopped at the threshold instead left 344 and 296 bytes and
the first forced another rotation on the very next commit (`SIGNOFF-REPAIR.11.4.1.6`).
