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

## 2026-10-04 — Qualified locally: nested provider input boundary (`PEER-COLLAB.4.3.2.2.2.2.1`)

`REASONBRAID-REPAIR-0706`. Shallow broker list check reproduced accepting nested
provider file/image URL and remote items; strict bounded text/function/reasoning
subset repairs pre-dispatch gap.7new/85 controls/two exact captured29389B
requests/fresh actual guest/book pass. Protected production endpoint/auth/TLS
next; no real key/provider spend/node/launch promotion, categories/G6/G7 unchanged.

## 2026-10-04 — Qualified locally: active guest cancellation (`PEER-COLLAB.4.3.2.2.2.1.3.3.2.2`)

`REASONBRAID-REPAIR-0705`. Actual admitted POST precedes cancelled guest/broker;
one call charge retained/no response or completed turn/partial bounded console,
all cleanup consumed. Three native pre-child refusals/current full pins/zero
source disk qualify;5new/78 controls/book pass. Local preparation/regression
parent done; production endpoint/auth/input next, categories/G6/G7 unchanged.

## 2026-10-04 — Qualified locally: actual complete prepared guest (`PEER-COLLAB.4.3.2.2.2.1.3.3.2.1`)

`REASONBRAID-REPAIR-0704`. Same pinned regular-file transport repairs silent
Darwin boot; serial CRLF parsing repaired. All8 physical checks/one synthetic
Codex turn/200+403+403 and full source/host-canary/cleanup proofs qualify,
5new/73 controls/book pass. Active cancellation/refusal and production/launch/
node/spend remain next; categories/G6/G7 unchanged.

## 2026-10-04 — Qualified locally: bounded paused VM diagnostic (`PEER-COLLAB.4.3.2.2.2.1.3.3.1`)

`REASONBRAID-REPAIR-0703`. Fixed guards/log cap/five pinned image FDs/separate
disk pass9new/65 controls/native paused startup/cancellation/current byte proofs.
Measured fdset access-mode gap repaired and graceful0 cancellation judge fixed;
full guest/Codex/production/launch false, categories/G6/G7 unchanged.

## 2026-10-04 — Qualified locally: complete private artifacts (`PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.4.4`)

`REASONBRAID-REPAIR-0702`. Native bounded eight-archive gzip/kernel/drivers and
sparse1GiB disk match independent complete byte proofs;13new/79 controls/book
pass, worker reaped. Artifact diagnostic qualifies; actual physical guest,
production and launch remain false, categories/G6/G7 unchanged.

## 2026-10-04 — Qualified locally: fixed generated content (`PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.4.3`)

`REASONBRAID-REPAIR-0701`. Required bridge omission repaired before assembly;
nine fixed generated entries/content/policy and protected physical prerequisite
scripts pass9new/40 controls/native metadata/book. Original diagnostic bytes
unchanged; composite/actual guest remain due, categories/G6/G7 unchanged.

## 2026-10-04 — Qualified locally: held prepared inputs (`PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.4.2`)

`REASONBRAID-REPAIR-0700`. Actual401MB private input and unchanged raw28517208B
base pass initial/consumed/private readback pins;15new/54 controls/native/book pass,
worker reaped. Generated contents/composite/private disk/physical guest remain
due; publisher admission and progress categories/G6/G7 unchanged.

## 2026-10-04 — Qualified locally: actual Codex prefix encoding (`PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.4.1`)

`REASONBRAID-REPAIR-0699`. Actual401687156B prefixed newc/54 entries/51 time
choices match prior public metadata and independent private/public readback;
7new/62 controls/book pass, worker reaped. Composite/private disk/generated
contents/guest remain due; no progress category/G6/G7 change.

## 2026-10-04 — Qualified locally: conditional guest placement (`PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.3.2`)

`REASONBRAID-REPAIR-0698`. Fixed metadata pins/exact45 overlays/generated
namespace/prefix/time plans pass14new/46 affected controls and native retained
source metadata; no prepared archive/VM/provider created. Physical transitions,
complete artifacts/disk and launch remain due; progress categories/G6/G7 unchanged.

## 2026-10-04 — Corrected: captured focused verification count (`PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.5.1`)

`REASONBRAID-DOC-0278`. The Writer-focused log passes8 tests, not the previously
claimed12. Exact summary/log SHA and correction are recorded; code, native results
and progress categories/G6/G7 remain unchanged. Placement policy resumes next.

## 2026-10-04 — Corrected: writer-cap explanation (`PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.5`)

`REASONBRAID-DOC-0277`. Encoder64 KiB policy and actual256 KiB shared Writer API
are distinct; native positive/negative boundary/readback verifies correction.
Code, qualified gzip results and progress categories/G6/G7 remain unchanged.

## 2026-10-04 — Measured: guest layer topology before placement (`PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.3.1`)

`REASONBRAID-DOC-0276`. Six qualified datasets/900 entries/855 paths/45 overlaps
measure three base symlink-to-directory changes, owned for explicit policy and
actual guest regression;6new/32 controls/book pass. No image/launch/provider
promotion; progress categories/G6/G7 unchanged.

## 2026-10-04 — Qualified locally: bounded gzip encoding (`PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.2`)

`REASONBRAID-REPAIR-0697`. Exact input verification before finish/footer, private
reserved streaming output and actual pinned base/two decoded readers qualify;
14new/50 controls/book pass, worker consumed. Placement/composite images/guest/
production remain due; progress categories/G6/G7 unchanged.

## 2026-10-04 — Qualified locally: base initramfs source contract (`PEER-COLLAB.4.3.2.2.2.1.3.2.3.3.1`)

`REASONBRAID-DOC-0275`.307 newc entries/one gzip/full decoded digest, public names
and two sampled bodies qualify;11new/55 controls/book pass, all jobs consumed.
Complete images/guest/signatures/production remain due; categories/G6/G7 unchanged.

## 2026-10-04 — Qualified locally: selected APK newc conversion (`PEER-COLLAB.4.3.2.2.2.1.3.2.3.2.2.3`)

`REASONBRAID-REPAIR-0696`. Three complete pinned two-pass selected conversions
match public snapshots/private full hashes and OS metadata;11new/98 controls pass,
all jobs consumed. Complete image/guest/signature/production qualification remains
due; progress categories and G6/G7 remain unchanged.

## 2026-10-04 — Daily artifact cleanup complete (`PEER-COLLAB.4.3.2.2.2.1.3.2.4`)

`REASONBRAID-DOC-0274`. One guarded cluster retirement/frozen manifest/residue
verify, retained evidence and publisher inputs preserved. No code/category/gate
change; protected selected APK newc conversion remains the next frontier.

## 2026-10-04 — Qualified locally: strict APK selected data (`PEER-COLLAB.4.3.2.2.2.1.3.2.3.2.2.2`)

`REASONBRAID-REPAIR-0695`. Explicit measured PAX/body/link checksum and full-section/
datahash policy selects24 guest entries from three pinned packages, matching
independent public datasets. Ten literal-target plus eight body checksums verify,
14new/87 controls/book pass, all workers consumed. Newc/images/guest/production
remain due; no category/security-gate change.

## 2026-10-04 — Qualified locally: APK compressed member hashes (`PEER-COLLAB.4.3.2.2.2.1.3.2.3.2.2.1`)

`REASONBRAID-REPAIR-0694`. Bounded consumed-member extents/digests agree with public
gzip decoding and separate pinned slices; actual three declared datahash values
match compressed data members. Eight new/73 controls/book pass, three workers
consumed. Strict conversion/signatures/image/guest/production remain due; no
category/security-gate change.

## 2026-10-04 — Qualified locally: actual APK format census (`PEER-COLLAB.4.3.2.2.2.1.3.2.3.2.1`)

`REASONBRAID-DOC-0273`. Three pinned packages agree across bounded raw/public
streaming datasets; measured sections/PAX and eight body checksums, six new/27
controls/book pass, three workers reaped. Declared datahash/signatures and strict
conversion/image/guest/production remain due; no category/security-gate change.

## 2026-10-04 — Qualified locally: protected ISO member stream (`PEER-COLLAB.4.3.2.2.2.1.3.2.3.1`)

`REASONBRAID-REPAIR-0693`. Held pinned stdin/private reserved stdout uses shared
monitored reader cleanup; separate diagnostic limits and truthful partial bytes.
Actual six members/listing/overflow/cancel and retained reference hashes pass,
13new/157 controls/original8 native guard scenarios/book pass, all jobs consumed.
APK/image/guest and production remain due; no category/security-gate change.

## 2026-10-04 — Qualified locally: actual pinned newc conversion (`PEER-COLLAB.4.3.2.2.2.1.3.2.2.3.2`)

`REASONBRAID-REPAIR-0692`. Held-source two-pass EOF/digest/metadata checks bind
streamed private output; explicit seconds-floor and independent newc readback.
Actual515/54 entry/body datasets agree with prior public references,15 new/144
controls/book pass; two guarded workers/seven public sample commands consumed.
Protected image/guest and production remain due; no category/security-gate change.

## 2026-10-03 — Qualified locally: bounded newc representation (`PEER-COLLAB.4.3.2.2.2.1.3.2.2.3.1`)

`REASONBRAID-REPAIR-0691`. Finite private emitter plans link groups/explicit time
precision, streams bounded bodies and retains partial bytes. Native synthetic
public reader and9 new/101 controls/book pass, four commands consumed. Actual
pinned conversion/images/guest and production still due; no category/gate promotion.

## 2026-10-03 — Qualified locally: independent bounded tar (`PEER-COLLAB.4.3.2.2.2.1.3.2.2.2.2.2`)

`REASONBRAID-REPAIR-0690`. Strict measured byte-format subset bounds provisional
entries/bodies and preserves guest metadata/links. Four actual per-entry datasets
byte-match public references,14 new/84 controls/book pass, children consumed.
Newc/images/guest and production still due; no overall category/security-gate change.

## 2026-10-03 — Repaired: absolute-root archive entry guard (`PEER-COLLAB.4.3.2.2.2.1.3.2.2.2.2.1`)

`REASONBRAID-REPAIR-0689`. Slash-only absolute entries now refuse before trimming
can alias relative root; shared pure guest paths preserve valid links. Six new/
47 controls and identical actual native census/book pass, two children consumed.
Strict parser/newc/images and launch remain due; no category/security-gate change.

## 2026-10-03 — Qualified locally: actual tar contract census (`PEER-COLLAB.4.3.2.2.2.1.3.2.2.2.1`)

`REASONBRAID-DOC-0272`. Pinned raw/public streaming passes measure older GNU/
POSIX+mtime and guest-root links, raw/body sums agree with prior reference.
Two native monitored children consumed,8 new/41 controls/book pass. Strict tar
parser/newc/images and launch remain due; no VM/provider, category/gate change.

## 2026-10-03 — Qualified locally: bounded gzip streams (`PEER-COLLAB.4.3.2.2.2.1.3.2.2.1`)

`REASONBRAID-REPAIR-0688`. Exact compressed extent, bounded framing/chunks and
provisional decoded bytes qualify over actual pinned packages against independent
readers. Four native monitored children consumed,13 new/33 controls/book pass.
Tar/newc/image assembly and production remain due; no VM/provider, overall status
categories, security gates and launch qualification unchanged.

## 2026-10-03 — Qualified locally: private streamed output (`PEER-COLLAB.4.3.2.2.2.1.3.2.1`)

`REASONBRAID-REPAIR-0687`. Held private prepared files reserve logical length/file
slots before bounded IO, retain partial evidence and distinguish sparse bytes/
allocated blocks/unknown physical overhead. Late Git-marker guard repaired;
9 new/51 affected native controls and book pass, all jobs consumed. Archive codec
and actual image assembly remain next; no VM/provider/node or category/gate change.


## 2026-10-03 — Qualified locally: monitored trusted-worker guards (`PEER-COLLAB.4.3.2.2.2.1.3.1.2.2.2`)

`REASONBRAID-REPAIR-0686`. Explicit sampled CPU/current footprint with bounded
pipes/deadline/cancel and owned cleanup qualifies on measured native host;
observed overshoot and unknown peak/tree retained. Hard/tree or unqualified host
requirements refuse pre-child. Eight native cases,20 controls/calibration/book
pass, all results consumed, no VM/provider. Streaming images next; launch false,
no overall category/security gate promotion.


## 2026-10-03 — Repaired: owned native group cleanup (`PEER-COLLAB.4.3.2.2.2.1.3.1.2.2.1`)

`REASONBRAID-REPAIR-0685`. Public unreaped observation keeps the leader PID
reserved until all group signals finish; diagnostic consumers share cleanup,
strict native zombie-only census handles measured Darwin EPERM. Six new/49
controls and actual query/metric regressions pass, book builds, jobs consumed.
No observed unrelated-process signal, VM/provider, production or category/gate
promotion; monitored guards/preparation remain next.


The entries before those above were rotated into reachable Git history at the
**thirty-sixth rotation** (`PEER-COLLAB.4.3.2.2.2.3.18.2`, which owns this ledger’s rotation). The exact predecessor — this file as it
stood at the commit named below, which is the object every retired record was
checked against before this notice was written — is:

```bash
git show 103c171a03c13b9ac93c59716da971aecfa13d56:LIVE_STATUS.md
```

That snapshot is 53633 bytes and 808 lines, and contains 75 dated
entries; its Git blob is `79c7b10dc201f2e5f7474d862beca9339105ce08` and its SHA-256 is
`c851426be0c7b134251066fce7224f9638277a93ff5b862b7e2211cf79bedbfe`. It carries the thirty-fifth rotation's
notice in turn, and each earlier notice names the one before it, so the chain
walks all the way back. `docs/decisions/2026-09-09_changelog-rotation.md` holds
the first transition's evidence.

⛔ **17 record(s) rotated out, 59 kept, lossless** — every retired heading was retrieved from the
predecessor named above before this notice was written, and every figure in it was re-derived from that object with
`git rev-parse`, `git cat-file` and SHA-256 rather than typed. ⭐ The cut is DERIVED, not chosen: it retires whole
records until the ledger has at least 10 commits of runway at the p90 entry size measured over the last
60 non-rotation commits — because two rotations that stopped at the threshold instead left 344 and 296 bytes and
the first forced another rotation on the very next commit (`SIGNOFF-REPAIR.11.4.1.6`).
