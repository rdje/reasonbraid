---
answers:
  - How will an open discover its complete directory and principal tenant scopes safely?
  - Why does guarded routing precede a separate complete effect transaction?
  - What will happen when an open needs nine scopes or its routing changes?
  - Which ordinary controls must qualify the complete open repair?
---
# Complete open coordination contract

- Owner: `PEER-COLLAB.4.3.2.2.2.3.14.3.2.1`, REPAIR-0729.
- Source base: `0643d93d6063460aa82599e57d17327bca1f876f` (R0728).
- Status: chosen implementation contract; production implementation and actual
  qualification remain `.14.3.2.2`. This record changes no executable behavior.
- Requirements: `ROADMAP.md` §§4,6.6,10.5,10.7; ADR-015 and corrected ADR-026;
  `docs/decisions/2026-09-09_tenant-authority-transaction-order.md`.

## Evidence and scope

Four immutable baselines qualify distinct open gaps: invitation-source
revocation (`.14.1`), cached directory time (`.14.2.1`), public direction
revocation after foreign selection (`.14.2.2`), and cross-tenant role retirement
(`.14.3.1`). Their producers are catalogued in
`docs/tasks/artifacts/peer-collab/README.md`. R0728 sources are restored and
all324 qualified post-fixture compiler inputs match; the design does not
replace an actual runtime result with source inference.

The current open commits standalone invitation admission, reads thread and
audience through the pool, then begins a separate serialized call/offers
transaction. Its foreign advertisement reads directory consent and role
retirement without retained partner guards and compares expiry to BEGIN-time
`now()`. Early middleware cannot fence later retirement of the calling role.

Open advertisement consumes current profiles/interests and role retirement;
it does not read node presence, imported execution consent, cards or panel
eligibility. Its required tenant set is therefore the target, the role
principal's identity/retirement routing scopes, and potential directory
partners. Origin/node scopes belong to response/close eligibility, not to
this advertisement. No remote offer is an automatic seat or imported grant.

## Guarded routing, then complete acquisition

Use one bounded routing transaction holding A Shared, with no advisory/domain
lock or admission. For a network call, return only the remote tenant IDs of
A's own accepted, directory-enabled, currently live directions. Evaluate those
local predicates under A's guard with database time after its guard wait.
Do not inspect the counterpart's policy, profiles or retirement in this phase.
Tenant-scope calls have no directory partner routes.

This avoids counting all revoked, disabled or expired historical partners
forever. It still includes a potential partner with no present matching
subscriber or effective counterpart: its enrollment or counterpart direction
can change, and their later policy read needs that partner's guard. Directory
visibility and recruitment remain independent flags; offers use visibility.

Read only minimal tenant routing IDs for a role principal: its enrollment
tenant and any retirement row's tenant. The latter protects even a stored
retirement route whose enrollment row is absent. No retirement outcome, grant,
profile or foreign policy is evaluated through this probe. A human has no
role-retirement scope. Preserve grant-only authorization compatibility when a
role ID has neither route; add no new enrollment condition to `ThreadInvite`.
The source supports that compatibility; its ordinary positive remains to run.

Release the routing context, then declare the complete deduplicated sorted
full-key set, all Shared, through the canonical transaction owner. The route
phase carries no admission or authority token into this final context. Acquire
all final guards before the per-tenant opens advisory lock or domain access.
Never upgrade a guard or acquire one after taking domain locks.

Use a single15s operation budget across both contexts, including their pool
acquisition and commit. Allocate each canonical context only the remaining
whole-millisecond duration, with lock/statement ceilings no greater than5s/10s
and no larger than that remaining total. An exhausted budget starts no second
context. The canonical owner still distinguishes pre-commit failure from
unconfirmed COMMIT; an outer timeout must not erase that distinction.

## Fresh final policy and binding checks

After complete acquisition and the opens advisory wait, re-read the principal
routing IDs and A's current potential partner IDs on the borrowed connection.
An enrollment binding change or newly required uncovered scope gets explicit
409 inspection/retry, with no foreign policy evaluation, guard upgrade or
automatic retry. A new retirement route in an already covered identity scope
is not a routing retry: freshly check retirement and return the existing403.
Recheck retirement before selecting invitation authority so that a queued
retired role produces no allowed invitation admission or domain rows.

Both grant/parent selection and its invitation record use current database
time after earlier waits. Set A's transaction-local RLS claim before the
tenant/thread/type-bound aggregate projection read. Decode only the matching
own row. Read a named initiating grant with both grant ID and A tenant in its
predicate, distinguishing an absent row from an existing unbounded row.
Missing/foreign initiating sources receive the same binding refusal, never
foreign audience policy or a borrowed bound. Preserve existing audience,
min/max and hidden-thread semantics for correctly bound data.

The directory `INSERT … SELECT` uses one current statement instant after all
preceding waits, including a call INSERT wait. Its bilateral accepted/visibility/
expiry predicate stays unchanged except for fresh time; retained partner guards
fence either direction writer and recipient retirement through commit. A
retirement or revocation ordered first affects the final fresh predicate;
an earlier guarded effect completes before its competing writer. Validity is
evaluated at its policy evaluation instant, not at HTTP delivery.

## Bound, refusals, records and uncertainty

One final operation supports at most eight distinct required tenant keys,
including A and any separate principal scopes. If initial routing exceeds
eight, acquire only the bounded target/principal set for refusal. Recheck the
current required set after waits. Admit under live own-tenant authority before
an authorized400 scope-limit refusal; do not evaluate any uncovered partner's
policy or silently truncate offers. If current scopes shrink to a set the
refusal context still does not cover, return409 for a fresh explicit retry.
Unauthorized callers receive their existing403 rather than scope information.

Commit invitation admission with calls/offers in the same final transaction.
Business refusals retain their applicable invitation evidence. Preserve caps8
per tenant and4 globally per initiator, their current count meanings and429
wire shape. Write the applicable storm refusal on the same connection and
commit it with its admission, with no call/offer. Refactor the single existing
storm-error producer for borrowed reuse; other callers retain their behavior.
SQL, admission, offer and refusal-record faults leave the transaction as
errors, rolling back provisional records/domain writes. Controlled deferred
faults can establish their observed rollback but do not make all COMMIT errors
proof of rollback. Never fabricate success, a receipt, or an automatic retry.

Shared principal guards fence retirement; they do not serialize simultaneous
opens using that principal across different call tenants. Global initiator-cap
coordination remains the independent P1 `.14.4`; this repair preserves its
meaning and does not claim that separate gap is fixed. Closing-principal
retirement remains source-only P1 `.3.18`, not part of this implementation.

## Required ordinary qualification

| Control family | Required observation |
| --- | --- |
| Both invitation revocation writers, earlier open and writer-first | writer waits for admitted effect; prior source change denies/no domain; live positive |
| Both directory expiry directions at witnessed advisory wait | post-wait expiry excludes foreign offer; finite live, already-expired and tenant-scope positives |
| Both public direction writers at selected foreign offer INSERT | writer waits through earlier offer commit; writer-first local-only and live positives |
| Foreign principal live, fresh retirement, earlier INSERT and queued guard | supported A grant/B role; earlier writer waits; queued/fresh retirement403 without allowed admission or domain |
| Local and foreign offered-role retirement | actual recipient guard orders retirement without requiring origin/node policy |
| Grant and parent expiry during preceding wait | fresh denied source/admission and no call/offers |
| Eight/nine scopes, duplicated principal/partner and many local roles | exact complete set; authorized400/no partial offers; one key per distinct tenant |
| Historical inactive partners, empty potential partner, tenant-scope call | historical routes do not permanently exhaust scope limit; potential current routes protected; no unrelated foreign read |
| Changed routing before final acquisition/recheck | explicit409/no foreign policy read or automatic retry; subsequent explicit fresh request may succeed |
| Actual projection/audience and malformed foreign initiating source | own claim/binding before decode; existing bounds preserved, foreign/missing source one refusal |
| Existing grant-only role without enrollment route | no new enrollment gate; own grant/thread checks and complete route semantics |
| Both caps and their typed records | existing counts/429 retained, exactly recorded refusal, no new call |
| Immediate/deferred audit/call/offer/refusal SQL faults | no successful partial effect; observed rollback qualified per fixture, COMMIT uncertainty preserved |
| Existing and adjacent suites | all profiles, cards/federation/MCP/retirement/authority/ordering as affected; strict all-target server lint/library/fmt |

Freeze actual implementation/producer inputs, retain complete raw logs before
interpretation, consume every runtime/diagnostic/holder job and verify native
teardown. Reconcile published API and namespace/fixture/read census annotations
through their public tooling, without submodule implementation inspection.
Update the book from planned to actual only after those results. Each complete
implementation leaf commits before the next PNT task; no partial repair lands.

Convert the historical producer controls into ordinary tests against the final
transaction semantics, without editing the immutable producers. In particular,
a held call INSERT will have no externally visible invitation admission yet:
that record now commits with the effect. Assert the selected final source after
commit, writer wait during the held phase, and rollback of the provisional
record on storage failure. Do not preserve a historical assertion that required
the defective detached admission to be visible while its domain effect waited.

## Design verification and remaining limits

The source/contract review covers canonical `Limits::shortened` and transaction
ownership/error mapping; own RLS claims and projections; authority selection/
records/retirement/issuance; recruitment serialization/counts/advertisement;
current storm refusal producer; and both ADRs with the recorded corrections.
All four saved baselines remain evidence about unchanged production. The
design is reviewable, not runtime-qualified: actual scope/deadline/atomicity
controls are required by `.14.3.2.2`, and no new performance or CI claim follows.
Focused book/pages/links/paths/ledger/doctrine checks and exact unchanged324
compiler pins accompany this doc-only design commit.

## Implementation note — 2026-10-05

REPAIR-0730 implements this chosen contract under `.14.3.2.2`; final
qualification is tracked in
`docs/decisions/2026-10-05_recruitment-open-retains-complete-coordination.md`.
The pre-effect scope recheck samples database time after admission/projection
waits, and the post-call routing/advertisement share a fresh sample after the
INSERT wait. The statement instant above means that shared policy-evaluation
sample, not BEGIN time or a guarantee through HTTP delivery. Separate actual
negative controls qualify the draft stale scope time and a pre-existing raw
thread-spelling defect. Canonical checked IDs bind projection, stored call,
reply and refusal target; complete final runtime/strict/library signoff remains
pending. The earlier source-state account is the historical R0729 design base.
