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

## 2026-10-05 — Qualified directory direction-order gap (`PEER-COLLAB.4.3.2.2.2.3.14.2.2`)

`REASONBRAID-REPAIR-0727`. Either public direction revoke commits while open
is held at the selected foreign offer INSERT; release commits call1/local1/
foreign1. Actual profiles127pass/two desired-wait failures/0ignored/0filtered;
all124 existing and three positives pass. Complete logs archived before parse,
370 inputs matched/original369 restored/qualified post-fixture324 compiler pins
exact; producer17046B reconstructed/public checks0. All jobs consumed/stopped
native evidence retained, exact processes absent/61372 refused61. Initial compile
alias defect corrected before qualified run. Invitation, expiry and direction-order
baselines now qualified;
complete P1 .14.3 next, then cap scope .14.4. Principal-role retirement source
obligation owned .14.3; actual cross-tenant behavior unqualified. No product,
standing category or G6/G7/G8 promotion.
Lossless Git rotation preserves historical entries and the standing table;
the55000-byte threshold stays unchanged.

## 2026-10-05 — Qualified directory-clock gap (`PEER-COLLAB.4.3.2.2.2.3.14.2.1`)

`REASONBRAID-REPAIR-0726`. Actual network opens commit foreign offer1/local
offer1 after either finite direction expires during a witnessed serialization
wait. Four new positives/all124 existing pass;128 PG passes/two desired-clock
failures/0ignored/0filtered/77.81s. Frozen370 pins match; original369 restored,
correct qualified post-fixture324 compiler bank exact. Producer reconstructed,
complete raw logs archived before parse. Job consumed/stopped cluster retained,
PG60572 absent/58580 refused61. Directory direction .14.2.2 next, then P1 complete
open repair .14.3; no production or standing-category/G6/G7/G8 promotion.

## 2026-10-05 — Qualified open-admission ordering gap (`PEER-COLLAB.4.3.2.2.2.3.14.1`)

`REASONBRAID-REPAIR-0725`. Actual public grant/boundary revocation commits while
an earlier admitted open waits at its INSERT; release then stores call1/local
offer1. Writer-first/live positives pass;127 actual PG passes/two desired-order
failures/0ignored/0filtered/78.39s. Frozen370 inputs match, source restored/all369
original pins exact; immutable producer verified, complete logs saved before
interpretation. Unchanged R0724 strict/library qualification reused. Job consumed,
stopped cluster retained/native PG94953 absent/57012 refused61. Directory .14.2
next, then combined P1 repair .14.3. No foreign offer/expired-consent or standing
category/G6/G7/G8 promotion.

## 2026-10-05 — Recruitment retains complete authority scopes (`PEER-COLLAB.4.3.2.2.2.3.9.2.2`)

`REASONBRAID-REPAIR-0724`. Response/close now acquire
complete canonical guards before call rows and retain borrowed admission/card/
effect work through commit. Explicit scope8/9 refusal/dedup/local10 and uncovered
binding retry preserve panel/admission semantics. Every response kind freshly
checks retirement; SQL errors roll back, business refusals retain admissions.
Six actual PG suites179pass/0fail/0ignored/0filtered with17 new controls. All369
runtime pins matched; successful cluster removed/native workspace process absent/
50619 refused. First strict lint0/43m56; owned API doc-comment-only correction
verified exactly, final strict0/11m27/library293 with four declared default ignores. Book/producer reference/retirement
claim limits corrected. Open .3.14 next, profile .3.15/MCP proposal .3.17 then
hidden .3.10/acceptance time .3.11; no live execution or standing-category/G6/G7/
G8 promotion. Remaining native/presence/receipt/journal/host work remains owned.
Census integration preserves43 writer routes; exact namespace adjudication
corrects precise26→22, identity9/tables10/residue0 unchanged. Shared45/45/check0,
admission7/7 and21 focused controls pass;13 fixture self-controls/35 plans pass.
Persistent tenant coordination keys retained by exact name, routing purge expanded;
fresh routing5/evaluation3 pass with zero failed, ignored or filtered tests, final
strict lint0/39m12. All324 compiler inputs exact, PG86146/workspace absent/54017
refused61; all jobs consumed. Close admission guarded; unrelated
evaluation-read inspection label corrected, historical book table narrowed.

Read-reach retains31 tables/derivations; offer reader order only and new internal
call-keyed joiner reader adjudicated; five restating documents censused.

## 2026-10-05 — Qualified gap: close's authority-lock order (`PEER-COLLAB.4.3.2.2.2.3.9.2.1`)

`REASONBRAID-REPAIR-0723`. Actual109 profiles baseline107pass/two desired-order
failures/0ignored/0filtered/70.17s. Public close owns the call row while its
separate admission waits on the canonical tenant guard: NOWAIT55P03 and actual
late-response row wait. Success200/late409 and minimum409/late200 preserve two
admissions. All367 inputs match; source restored/all321 qualified source hashes
reverified, prior R0721 lint/library/PG reused. Failed cluster stopped/native
PG22691 absent/63619 refused; jobs consumed. Both baseline producers now tracked
and exact public apply/hash checks pass. Complete close/response/origin/scope-limit
repair .9.2.2 next, then P1 open coordination/time .3.14 before hidden .3.10.
No demonstrated future-patch deadlock or standing-category/G6/G7/G8 promotion.

## 2026-10-05 — Daily artifact cleanup complete (`PEER-COLLAB.4.3.2.2.2.3.13`)

`REASONBRAID-DOC-0279`. Guarded frozen empty manifest/residue agree zero
removals/zero bytes,268 protected clusters retained/0 retirable;12 PG payload
fixtures kept whole,0 reducible. Nine newer proof clusters directly cited before
census; FIFO metadata/publisher3 pins/APK3 output hashes unchanged. Preserve9675
incremental cache bins; no checked build logs. Jobs consumed/book/live docs
synced. Complete recruitment ordering .3.9.2 next; no product behavior,
qualification-category or G6/G7/G8 change.

## 2026-10-05 — Qualified gap: remote-join revocation order (`PEER-COLLAB.4.3.2.2.2.3.9.1`)

`REASONBRAID-REPAIR-0722`. Actual unchanged-production112-test PG baseline:
110pass/two desired-order failures/zero ignored or filtered,69.63s runtime.
Either public direction revoke completes while the earlier join's INSERT is
held after consent/card read; release stores join_request/card/local roles0.
Writer-first and live controls pass. All367 inputs match; failed cluster stopped,
native PG19107 absent/61884 refused, jobs consumed. Temporary tests restored
byte-exact; current source retains R0721's strict/library/125-PG qualification.
Book records the limit; parent .3.9 owns complete close/response guard order and
third-node binding repair .3.9.2 next. Hidden-call .3.10/acceptance clock .3.11
precede late receipts; presence time .3.12 follows native setup before host.
No unauthorized-overlap, automatic seat, live execution or category/gate claim.

## 2026-10-05 — Repaired: recruitment expiry after waits (`PEER-COLLAB.4.3.2.2.2.3.7`)

`REASONBRAID-REPAIR-0721`.

Both directions now use fresh statement time after guarded card-import or
remote-join call-row waits. Four actual baseline effects reproduced; final125
PG controls pass (cards12/profiles107/federation6, zero ignored/filtered), with
finite live-pair positives. Server library293/four declared ignores, strict
server lint/fmt/book/pages pass; final367 inputs match, jobs consumed and
successful clusters removed/native endpoints closed. DEV lossless rotation30
retires24/keeps55 with threshold unchanged. Book corrects stale-feature and
snapshot claims, records hidden-target/revocation qualification limits. Next
owned P1 .3.9 revocation ordering, then .3.10 hidden-call equivalence, followed
by late receipts/report/journal and .3.8 native setup before host admission.
No live billing/deployment claim or standing-category/G6/G7/G8 promotion.

## 2026-10-04 — Repaired: central offer retention (`PEER-COLLAB.4.3.2.2.2.3.6.2.2`)

`REASONBRAID-REPAIR-0720`. Work offers atomically retain potentially consumed
central allowance past expiry, with guarded fresh-time eligibility and stable
row locks. Replay stamps remain first instants; closed/expired/foreign work is
withheld, unoffered expiry still frees allowance. Migration127 backfills bound
active offers and fixes the delivery view's statement-time expiry; inspection
and breaker predicates agree without fabricated usage or unknown outcomes.
Seven actual PG suites137 pass/0fail/0ignored/0filtered, eleven new controls and
stronger revision assertions; Core budget7/Server library293 pass (79 filtered/
four declared ignores), strict Core/Server lint/fmt/book/pages pass. Sole schema
change corrects expiry prose; wire constraints/frozen5 schemas/channel6/SDK1 stay.
Guarded recruitment-time qualification .3.7 next; late receipt/report/journal
and owned native test setup .3.8 follow. Synthetic local qualification only;
no live billing/deployment claim or standing-category/G6/G7/G8 promotion.

## 2026-10-04 — Qualified defect: central ordinary failure expiry (`PEER-COLLAB.4.3.2.2.2.3.6.2.1`)

`REASONBRAID-REPAIR-0719`. Actual worker/SQLite/PG baseline dispatches once,
keeps failed state/no contribution and emits a terminal dead letter; central
active hold remains unmeasured/unstamped and full ceiling is re-lent after the
supplied ledger clock passes expiry. Existing25 controls pass, desired-denial
alone fails rc101/0ignored. Exact original source restored,
private inputs/logs/journals and stopped-cluster proof retained. Strict lint
passes; fmt/book/pages/path/ledger checks pass. Operator controls pass.
LIVE rotation34 retires8/keeps67, full retired bodies reachable/table unchanged;
unchanged55000 threshold and derived runway restored.
Production repair pending in delivery protection .6.2.2, versioned receipt/server
settlement .6.2.3, atomic node failure journal/delivery .6.2.4. Synthetic accounting
qualification only; no live billing/deployment claim, categories/G6/G7 unchanged.

## 2026-10-04 — Repaired: failed-attempt token settlement (`PEER-COLLAB.4.3.2.2.2.3.6.1`)

`REASONBRAID-REPAIR-0718`. Three zero-token failures reproduced; direct/proven
failure and local output overflow now keep unmeasured tokens at their holds.
Failed state/absent usage/measured time/no retry and pre-dispatch release pass.
All10 budget/full248 node+core tests pass/0fail/5declared default-ignored, strict
lint/fmt/book/pages/path checks pass; source pins stable, diagnostics retained.
SDK1/core arithmetic unchanged. Local supervisor behavior repaired; central
ordinary failure settlement .6.2 next. No live billing/deployment qualification;
categories/G6/G7 unchanged.

## 2026-10-04 — Repaired: owned lifecycle-test cleanup (`PEER-COLLAB.4.3.2.2.2.3.5.2`)

`REASONBRAID-REPAIR-0717`. Three external PID signal blocks/two unused abandon
loops removed; held-guard termination/reaping and independent cancellation pass.
Actual unwind EOF/reaping and silent startup bound, all95 adapter tests/strict
lint/fmt/current book/pages/path checks pass; one intentional private panic FIFO
retained, ordinary fixtures gone. Test-cleanup parent done; host admission next.
No production adapter/SDK/package/VM/provider change; categories/G6/G7 unchanged.

## 2026-10-04 — Qualified locally: test lifetime guard (`PEER-COLLAB.4.3.2.2.2.3.5.1`)

`REASONBRAID-REPAIR-0716`. Private held FIFO/native two-child EOF proof and three
actual uncancelled closure/Drop controls pass; full93 adapter tests/strict lint/
fmt/book/pages pass, successful lifetime fixtures removed. Test-only feature,
no production adapter/SDK change; legacy PID fallback adoption .5.2 remains next.
Provider/VM0, categories/G6/G7 unchanged.

## 2026-10-04 — Verified: invalid Codex usage (`PEER-COLLAB.4.3.2.2.2.3.1`)

`REASONBRAID-REPAIR-0715`. Public normalizer reproduces negative counts,
negative-reasoning undercount and debug overflow; checked nonnegative mapping
keeps unsupported dimensions unknown and preserves valid counts/SDK1. Four
new controls/final90 adapter tests/strict lint/book/fmt/docpaths pass; first
denied-ps failures retained/native observation rerun verified. Stale-PID test
cleanup .3.5 owned next before host accounting.
Provider0/guest authority false, categories/G6/G7 unchanged.

## 2026-10-04 — Qualified locally: credential TLS lifecycle (`PEER-COLLAB.4.3.2.2.2.2.3.2.2.3.2`)

`REASONBRAID-REPAIR-0714`. Trust/name/lower-TLS fail beforeHTTP, active cancel/
deadline prove matching POST arrival+held response/zero admitted bytes. Seven
actual no-child refusals/four same-byte distinct pairs, ten consumed children/
three fixture POSTs/seven new103 controls/private proof/book pass; CLIstderr0.
Local input/auth/TLS parents done; host ID/usage/spend/journal next, provider0/VM0/
production/launch/categories/G6/G7 unchanged.

## 2026-10-04 — Qualified locally: actual adverse TLS responses (`PEER-COLLAB.4.3.2.2.2.2.3.2.2.3.1`)

`REASONBRAID-REPAIR-0713`. One positive/nine actual raw+escaped key/status/type/
redirect/duplicate/partial/oversize cases pass coarse/private admission. Ten
fixture POSTs/twelve children/all source/FD/thread cleanup, seven new/96 controls/
current proof/book pass; output-limit partial truthful, stderr0/no raw file.
Trust/cancel/deadline/identity next; provider0/VM0/production/spend/launch false,
categories/G6/G7 unchanged.

## 2026-10-04 — Qualified locally: one protected credential TLS fixture (`PEER-COLLAB.4.3.2.2.2.2.3.2.2.2`)

`REASONBRAID-REPAIR-0712`. Held body/CA/runtime/key stdin and actual monitored
private response admission pass one synthetic Authorization POST/TLS1.3/2024B.
Eleven new/89 controls/native current proof/book pass; three children and all
FDs/groups/pipes/threads consumed, no header file/stderr0. External provider0/VM0;
native adverse cases/ID/usage/spend/production/launch next, categories/G6/G7 unchanged.

## 2026-10-04 — Qualified locally: private provider response filter (`PEER-COLLAB.4.3.2.2.2.2.3.2.2.1`)

`REASONBRAID-REPAIR-0711`. Bounded strict SSE/JSON/status/TLS/type/cleanup data
admission and raw/escaped credential refusal preserve six-event2024B fixture.
Nine new/55 controls/native private readback/book pass; synthetic child evidence,
actual starts0/HTTP0/VM0/provider0. Actual TLS producer/ID/usage/spend/production/
node/launch remain separate, categories/G6/G7 unchanged.

## 2026-10-04 — Qualified locally: anonymous credential stdin (`PEER-COLLAB.4.3.2.2.2.2.3.2.1`)

`REASONBRAID-REPAIR-0710`. Checked lease/anonymous pipe/private monitored seam
passes native stdin-only/key-FD absent/one reaped child/four zero-child refusals.
Nine new/57 controls/current private readback/book pass; nonblocking prefill and
exact Boolean evidence repair qualify, stderr0. No header file/key hash/HTTP/VM/
provider/spend or launch; credential TLS integration next, categories/G6/G7 unchanged.

## 2026-10-04 — Qualified locally: installed provider TLS contract (`PEER-COLLAB.4.3.2.2.2.2.3.1`)

`REASONBRAID-REPAIR-0709`. Distinct installed8.22.0/OpenSSL3.6.4 curl passes
actual loopback TLS1.3/trust/name/lower-version/redirect controls with no API key.
OS curl minimum gap rooted with physicalTLS1.2 downgrade contrast; fixture
syntax/disconnect diagnostics repaired. Eleven new/59 controls/current proof/
book pass, nine children/threads consumed. Two synthetic fixture HTTP POSTs,
external provider0/VM0; system trust positive/credential transport/production/
node/spend/launch remain unqualified, categories/G6/G7 unchanged.

## 2026-10-04 — Qualified locally: protected synthetic credential lease (`PEER-COLLAB.4.3.2.2.2.2.2.2`)

`REASONBRAID-REPAIR-0708`. Typed input/deadline/cancel precede bounded private
versioned key access; held identities and redacted stdin-only handoff qualify.
Nine new/39 controls/native synthetic child/replacement/current proof/book pass,
all jobs consumed. No real key/provider/VM/spend; actual TLS fixtures next.
Configuration/lease parent done; production/node/launch/categories/G6/G7 unchanged.

## 2026-10-04 — Qualified locally: protected provider configuration intent (`PEER-COLLAB.4.3.2.2.2.2.2.1`)

`REASONBRAID-REPAIR-0707`. Private bounded operator endpoint/model/TLS intent and
versioned credential reference qualify with key absent/reads0/provider0/VM0.
Same-byte name replacement/current CLI proof and abbreviated numeric-host repair
pass8new/30 controls/book. JIT key lease/actual TLS remain next; configuration
never promotes transport/production/node/launch, categories/G6/G7 unchanged.

The entries before those above were rotated into reachable Git history at the
**thirty-seventh rotation** (`PEER-COLLAB.4.3.2.2.2.3.20.4.2.1`, which owns this ledger’s rotation). The exact predecessor — this file as it
stood at the commit named below, which is the object every retired record was
checked against before this notice was written — is:

```bash
git show b856f5ecb25eff5b1a29f90b070f65d4aa1e3f3a:LIVE_STATUS.md
```

That snapshot is 53317 bytes and 776 lines, and contains 66 dated
entries; its Git blob is `b8f655f6a59891613da8cc19aba9f6cb7a72c3e5` and its SHA-256 is
`082e93edee0fdd33b3bdd5340b93cce15d0659ce4158ffa38e36cb1033dcc3e5`. It carries the thirty-sixth rotation's
notice in turn, and each earlier notice names the one before it, so the chain
walks all the way back. `docs/decisions/2026-09-09_changelog-rotation.md` holds
the first transition's evidence.

⛔ **29 record(s) rotated out, 38 kept, lossless** — every retired heading was retrieved from the
predecessor named above before this notice was written, and every figure in it was re-derived from that object with
`git rev-parse`, `git cat-file` and SHA-256 rather than typed. ⭐ The cut is DERIVED, not chosen: it retires whole
records until the ledger has at least 10 commits of runway at the p90 entry size measured over the last
60 non-rotation commits — because two rotations that stopped at the threshold instead left 344 and 296 bytes and
the first forced another rotation on the very next commit (`SIGNOFF-REPAIR.11.4.1.6`).
