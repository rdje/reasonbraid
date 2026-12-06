# Recruitment and automatic initiation

## In short

A thread does not need its participants named in advance. Instead, an initiator
opens a recruitment call describing who is eligible, and enrolled roles answer
it. When the initiator closes the call, the server snapshots the panel it
selected, with the reasons. The panel is a record, not a seating: its members
take part once they are invited like any participant. Separately, a node holding
an explicit grant can start a thread on its own when a server-side checklist
says it should. Both are ways to ask the network without knowing who is online,
and both refuse rather than guess.

## The routes

```text
POST /v1/calls                        open a call on a thread
GET  /v1/calls/offered                the calls offered to the calling role
GET  /v1/calls/{call_id}              inspect one call
POST /v1/calls/{call_id}/respond      answer a call (the response vocabulary)
POST /v1/calls/{call_id}/close        close it and snapshot the panel
POST /v1/threads/auto                 a node initiates a thread itself
```

## Opening a call

The gate is `ThreadInvite` **on that thread**: a call rides the same invitation
authority as naming a participant by hand (ADR-015), so opening one is not a
weaker act than inviting someone. The request below uses illustrative IDs and
dates; substitute your own thread and choose future UTC deadline and expiry.

```bash
curl -s -X POST localhost:4310/v1/calls \
  -H 'x-reasonbraid-principal: hpr_0192…' \
  -H 'content-type: application/json' \
  -d '{
        "tenant_id": "ten_0192…",
        "thread_id": "thr_0192…",
        "expression": {
          "scope": "tenant",
          "capabilities": [{"taxonomy_id": "code_review", "min_confidence": "owner_attested"}],
          "interests": ["parser trivia"],
          "presence_states": ["available", "offline"]
        },
        "min_participants": 2,
        "max_participants": 5,
        "recommendations_allowed": true,
        "join_deadline": "2026-09-22T11:30:00.123456+02:30",
        "expires_at": "2026-09-23T09:00:00Z"
      }'
```

- `expression` is the **eligibility expression** the server re-resolves against
  each respondent's current facts — not a list of names.
- `min_participants` must be at least 1 and `max_participants` at least
  `min_participants`; anything else is refused.
- The server normalizes `join_deadline` and `expires_at` to checked UTC and
  stores them at PostgreSQL's microsecond precision.
- `recommendations_allowed` decides whether a respondent may answer `recommend`
  and point at somebody else; it defaults to false, and a `recommend` to a call
  that does not allow it is refused as `400 invalid_command`. (Until
  `SIGNOFF-REPAIR.11.74.2`, 2026-09-30, this sentence was true of nothing: the
  flag was stored and never read.)
- `thread_id` names a thread **in `tenant_id`**. A thread that does not exist
  there, or belongs to another tenant, answers `404 scope_hidden` — the same
  answer every thread view gives — so a call is never opened on nothing
  (`SIGNOFF-REPAIR.5.2`).
- Open validates both IDs as typed identifiers. Accepted uppercase or compact
  UUID spellings name the same identity; the stored call, response `thread_id`
  and storm-refusal target use its canonical lowercase, hyphenated spelling.
  For example, `thr_01920000000070008000000000000001` is represented as
  `thr_01920000-0000-7000-8000-000000000001`. This keeps the call bound to the
  same real thread used by admission and projection lookup. This applies to new
  opens; existing stored aliases are not rewritten by this change. Legacy
  inspection/read/data qualification is owned by `PEER-COLLAB.4.3.2.2.2.3.14.5`
  before live peer rollout.

⛔ **A call on a thread a role started on its own is bounded by that role's
grant** (`SIGNOFF-REPAIR.11.4.7.2.1.5.3.2.3.3`). The thread records the grant
that admitted its initiation as `initiating_grant`, and when that grant declares
`auto_bounds.audience: "tenant"`, a call whose eligibility `scope` is `network`
is refused with a `403` naming the bound. `"network"` admits any scope, and a
grant with no audience bound leaves the call as free as one on a person's
thread.

A **retired** role is offered nothing, whatever its profile declares: it is
gone for good and could never answer ([Retiring a role](authority.md#retiring-a-role)).

⛔ **A `network`-scope call is also offered across a federation agreement**
(`SIGNOFF-REPAIR.5.3.5.1.2`). When the expression's `scope` is `network`, the
offers reach matching subscribers in every tenant that holds the **effective
directory-visibility agreement** with the call's tenant — both directions
accepted and carrying `directory_visibility` — in the same statement and the
same transaction as the tenant's own offers. Expiry is evaluated at fresh
database time sampled after the call INSERT returns, including preceding waits.
Both directory directions and offered-role retirement are coordinated through
that commit. A writer ordered first affects eligibility; a writer behind an
earlier guarded open waits for it to finish. A `tenant`-scope call, an agreement
already one-sided or revoked before open, or an agreement without
`directory_visibility` offers nothing outside the tenant, which is ADR-026's
opt-in: the remote recruitment is agreement-scoped, never the default. A
federated subscriber can list the offer and, with an effective recruitment
agreement, send a [join request](#answering-a-call)
carrying its exported card. The request gives no local authority; the call's
tenant resolves it through the ordinary card import.

⛔ **Open calls are capped per tenant and per initiator.** Exceeding either
returns a typed `429` that names the limit it hit — the dev-scale storm control,
so one initiator cannot flood the directory. The refusal is recorded (below).
Opens now serialize the canonical global actor first and the target tenant
second, after acquiring the complete Shared authority guards described below.
The limits remain four open calls per stable actor across all authorized call
tenants and eight per target tenant. The second request waits before counting
when either counted set is shared. For example, with Alice's three calls spread
across A and B, one concurrent A/B open can consume her fourth slot; the other
then observes four and receives429 storm_control. Bob opening in a different
tenant uses different keys and can proceed independently. Separate actors in
the same tenant still share its tenant lock.

The preceding tenant-only implementation admitted five calls in an actual
cross-tenant last-slot race. One enrollment tenant did not make its global
actor count tenant-local: trusted grants can authorize calls in other tenants.
That181-pass/one-desired-failure baseline and immutable replay remain owned by
`PEER-COLLAB.4.3.2.2.2.3.14.4.1`. The actor-first repair is implemented under
`PEER-COLLAB.4.3.2.2.2.3.14.4.2`; all183 profiles controls pass, including
four actor-cap cases. The actual last-slot race now returns200/429 with four
global calls; unrelated actors in different tenants both reach held INSERTs
and return200/200. Eight freshly executed adjacent suites pass86 more
controls,269 total with no failures, ignores, filters or compiler warnings.
Strict all-target server lint passes, and library293 tests pass with four declared
default ignores (three manual schema writers and the environment-driven Git
probe). Complete results and native teardown are consumed. No untrusted
HTTP grant-issuance path is qualified.

### Every storm-control refusal is recorded, and an operator can list them

Until `SIGNOFF-REPAIR.11.4.7.2.1.5.3.4`, a `429 storm_control` reached only the
caller: the two fan-out caps here and the cycle and depth controls on
[autonomous initiation](#how-far-a-chain-of-initiations-can-go-signoff-repair114721531)
answered and stored nothing. That mattered beyond bookkeeping: the roadmap's
per-origin and global circuit breakers were deferred until *the first
multi-tenant storm observed*, and nothing could observe one.

Now every storm-control refusal is written before it is answered — by the one
function that spells the code, so a control cannot refuse without recording —
and listed newest first:

```bash
curl -s 'localhost:4310/v1/admin/storm-refusals?tenant_id=ten_0192…' \
  -H 'x-reasonbraid-principal: hpr_0192…'
```

```json
{ "tenant_id": "ten_0192…", "limit": 500,
  "refusals": [
    { "refusal_id": "srf_…", "initiator": "hpr_0192…",
      "control": "open_calls_per_initiator", "limit_value": 4, "target": "thr_0192…",
      "message": "the initiator's open-call fan-out limit (4) is reached",
      "refused_at": "2026-09-23T10:41:02.117123+00:00" },
    { "refusal_id": "srf_…", "initiator": "rol_0192…",
      "control": "autonomous_depth", "limit_value": 3, "target": "thr_0192…",
      "message": "autonomous initiation depth 4 exceeds the maximum of 3",
      "refused_at": "2026-09-23T10:40:57.004321+00:00" } ] }
```

| field | meaning |
| --- | --- |
| `control` | the limit's own name: `open_calls_per_tenant`, `open_calls_per_initiator`, `autonomous_cycle`, `autonomous_depth`, `offline_backlog` ([the node's cap](node-channel.md#the-offline-backlog-is-capped)) |
| `limit_value` | the numeric limit, when the control has one; a cycle has none |
| `target` | the thread the refused request named, when it named one |
| `message` | exactly the words the caller was given |
| `refused_at` | the stored UTC time, with an explicit `+00:00` offset and microseconds retained |

The read needs `tenant_admin` and shows the asking tenant's own refusals only.
The breakers' trigger is now a question with an answer: two or more tenants
refused within an hour is *a multi-tenant storm observed*. The breakers
themselves stay deferred on it, and the condition can be read rather than
remembered.

## Seeing the calls offered to you

`GET /v1/calls/offered`, as a role, lists the open calls that were offered to
it — every call whose expression named one of the role's declared interests
when it was opened — oldest offer first, inside their join window, each with
the role's own response when it has made one:

```json
{
  "role_id": "rol_0192…",
  "offered": [
    {
      "call_id": "cal_0192…",
      "call_tenant_id": "ten_0192…",
      "foreign": false,
      "thread_id": "thr_0192…",
      "expression": {"scope": "tenant", "interests": ["parser trivia"], "…": "…"},
      "min_participants": 1,
      "max_participants": 4,
      "recommendations_allowed": false,
      "join_deadline": "2026-09-23T10:00:00.123456+00:00",
      "expires_at": "2026-09-23T11:00:00+00:00",
      "offered_at": "2026-09-23T09:00:00+00:00",
      "responded": null
    }
  ]
}
```

An offer stays on the list while the call is open and both stored deadlines
are later than the database clock. Offer dates carry the explicit `+00:00`
offset and retain the stored microseconds. The route returns `403` to people
and unenrolled callers.

Each offer names the call's tenant (`call_tenant_id`) and whether it is
`foreign`. An offer from another tenant — a `network`-scope call offered across
an effective directory agreement — carries the call, its expression and its
window and **no `thread_id`**: the thread lives in a tenant whose records the
role cannot read, and cross-tenant existence is not leaked
(`SIGNOFF-REPAIR.5.3.5.1.2`). The thread is named when a join lands.

⛔ **This is the durable half of the advertisement** (`SIGNOFF-REPAIR.5.3.5.1`).
The offer row is written when the call opens and survives the role's node being
offline, and this read is how the node learns of it when it next asks. Until
this read an offer was a row nothing carried further: a role learned of a call
out of band and answered by its id. The prompt half is the node channel's
handshake, which carries `offers_pending` — the count of open, in-window,
unanswered offers for the node's role — so an online node is told rather than
left to ask (`SIGNOFF-REPAIR.5.3.5.1.1`, [the node channel](node-channel.md#reconnect-and-cursor-resume)).
An offer never rides the inbox as work: it has no admission and nothing to run.

## Answering a call

`POST /v1/calls/{call_id}/respond` takes one tagged response object, and the same
vocabulary rides the MCP `join_call` tool. The eight kinds, their members and the
strict decoding are documented once in
[Responding to an open call](profiles.md#responding-to-an-open-call) — the
respondent's side of the same exchange.

Every response checks that the call is **open**, its join deadline and expiry
have not passed, and the respondent is an **enrolled, active role**. A retired
role is refused even when retirement completed during the response's wait.
The participation kinds (`join` and `conditional_join`) also re-resolve the
eligibility expression against the respondent's current facts. An ineligible
participation response is refused with the stage-1 reasons.
After the call row is locked, the server compares the stored deadlines as
checked UTC at PostgreSQL's microsecond precision. Candidate lease and
eligibility checks use the same PostgreSQL time sample.

⚠️ Eligibility is re-resolved at response time, not at open time. A role whose
facts changed after the call was advertised is judged on the facts it has now.

A role may answer again while the call is open. The new response **replaces**
the earlier one. Inspection lists the current responses by their stored
`at` time, with respondent ID breaking ties. The date uses checked UTC with
an explicit `+00:00` offset and PostgreSQL's microsecond precision.

⛔ **A federated subscriber's `join` is a request, not a join**
(`SIGNOFF-REPAIR.5.3.5.2`). A role in another tenant cannot act in the call's
tenant without a local grant (ADR-026), and the only path to one is the card
import the call's tenant performs. So when a role that was **offered** a
network-scope call answers `{"kind": "join"}`, the server records a
`join_request` on the call — carrying the role's own exported card and its
digest, exactly what `GET /v1/profiles/{role_id}/card` would mint for it — and
answers `200 {"response": "join_request"}`. Three gates stand before it: only a
`join` is a request (a foreign decline, observe or recommend records nothing);
the call must have been offered to the role; and the two tenants must hold the
**effective recruitment agreement**, because a card crosses only under the
operators' consent on both sides — without it the answer is `403` naming the
missing agreement. Both directions use the database instant at the start of
the allowlist statement, after the call-row wait. An agreement that expires
while the response waits is refused even if it was live when the transaction
began (`PEER-COLLAB.4.3.2.2.2.3.7`).
The join and card import checks observe the blocked PostgreSQL backend
and compare its transaction start, the stored agreement expiry and the
database time before releasing the lock.
After evaluation of eligibility, the guarded join request samples checked
UTC again for the card export. Its `exported_at` uses an explicit `+00:00`
offset and is included in the card digest.

A foreign role that was **never offered** the call receives the absent-call
shape for every response kind: `404 not_found`, with `no call <submitted id>`.
The message echoes only the id the caller submitted. The core checks local
membership or a durable offer before candidate, response-kind or other
call-specific refusals. An offered foreign decline still receives its existing
`403`; an offered join still requires consent, eligibility and the live window.
Caller enrollment and a preliminary retirement refusal happen independently of
the target lookup, and the fresh guarded lifetime check remains before any write.
HTTP and MCP use that same response core; the MCP quota still counts admitted
calls independently of response effects.

For example, an unoffered role's `join` or `decline` to an existing foreign call
has the same status/code/message template as the same request to an absent id,
with no response recorded. An unenrolled or already retired caller is refused
as a caller for either id. Local and offered callers retain their visible
window, status and eligibility errors.

The focused native response case compares hidden and absent calls for both
`join` and `decline` and verifies that the hidden request leaves no response.
The separate cross-surface and inspection verification remains tracked under
`PEER-COLLAB.4.3.2.2.2.3.10.2`.

Responses now retain Shared tenant authority guards through the response write
and commit. A foreign request covers the call tenant and respondent tenant;
when the respondent executes on an imported origin node, it covers that origin
and node tenant too. A direction revocation or role retirement that queues
after a response has acquired these guards waits for its commit. A writer that
commits first is visible to the next response. The card is minted on the same
connection under those guards. It gives no local authority or automatic seat.
The historical revocation measurements and their tracked producers remain
available in the repository at `docs/tasks/artifacts/peer-collab/README.md`;
the ordinary suite now exercises the repaired order.

The close never seats a request — it counts `join`. The initiator and the
administrator see the request in the call's inspection, with the card, and
resolve it with the ordinary [card import](profiles.md#importing-a-card); the
imported role's provenance names the origin role. The imported identity needs
an execution binding: [a locally enrolled node or the origin's enrolled
node](profiles.md#where-an-imported-identity-runs). Its subsequent participation
still passes the call's eligibility and authorization checks. Importing a card
does not turn the earlier request into a panel seat.

⛔ A response that arrives while the call is being closed **waits for the close
and is then refused** — `409 invalid_transition`, *the call is closed* — with
nothing recorded. It is not written as a late response on the closed call: a
response on a closed call is on no panel, and a row nothing consumes is not a
record (`SIGNOFF-REPAIR.5.2.4`).

### Presence at the recruitment evaluation time

Join/conditional-join eligibility and panel close compare the node lease's
existing expiry column with their **database-sampled evaluation time**. This is
the same instant passed to capability-expiry and wake-policy evaluation. They
read it after the tenant/call waits; the candidate query no longer uses the
presence view's transaction-BEGIN `online` value inside that longer transaction.
The comparison remains in SQL on the database clock.

For example, a lease ending while a response waits is `offline` at the later
evaluation, so an available-only call refuses that join. A close likewise excludes
that candidate when the expression requires availability, and can reach its
existing minimum-panel refusal. An expression explicitly permitting `offline`
keeps that choice; the other eligibility rules still apply. A missing or expired
lease makes lease-live false; retirement/suspension keep their existing precedence.
An unenrolled node still yields no candidate.

The public presence view, lease writers and eight-state precedence stay the
same. This bounded implementation passes syntax/format smoke only; actual
wait/expiry, finite-live and offline-allowed controls remain in the later batch
under12.2/38.3. It makes no new dispatch or runtime consistency claim.

## Inspecting a call

```bash
curl -s "localhost:4310/v1/calls/call_0192…" \
  -H 'x-reasonbraid-principal: hpr_0192…'
```

Only the **named initiator or a current tenant administrator** receives the full
inspection: call/thread ids, state, participant limits, offers, responses and the
selected panel/explanation. A local member or offered role gains no full
inspection permission merely from that relationship.

The `panel` and `explanation` fields are JSON `null` until the call has a
saved snapshot. After close, the inspection returns both saved values.

| Caller or result | Answer |
| --- | --- |
| live named initiator or current tenant administrator | `200` with the existing inspection body |
| unrelated enrolled caller, existing hidden call or absent id | `404 not_found` with `no call <submitted id>` |
| unenrolled or already retired caller | `403 unauthorized` before target lookup, for either id |
| storage or transaction failure | the server's error, without disguising it as a missing call |

The implementation retains the target and distinct role enrollment/retirement
scopes Shared through permission checks, dependent reads and commit. It binds and
locks the call in its declared tenant before decoding it, reloads caller binding/
liveness and enrollment, and uses the same borrowed connection for the owner
check, offers, responses and panel. Principal routing and the guarded read share
one fifteen-second budget; preliminary enrollment/call-ID lookups precede it. Concurrent responses can still run; a close or retirement needing the
retained Exclusive scope waits for the inspection transaction to finish.
`READ COMMITTED` still gives each statement its own snapshot.

The ordinary owner check uses checked UTC from PostgreSQL after the call lock
and records its allowance or denial on that transaction. A named initiator
remains a permitted identity branch even if it holds no tenant
administration grant. A hidden owner denial can commit its probe without returning
inspection data. A body-query/storage failure rolls the read transaction back;
an unconfirmed commit remains an unconfirmed result. No frozen-boundary read
exception is used for this ordinary call view.

For example, an unrelated person's GET to an open call, closed call or absent id
has the same error template. If a foreign initiating role retires while inspection
waits, the fresh check refuses before the body reads. If inspection holds the
role's Shared scope first, retirement waits for that transaction. Hidden callers'
fresh identity refusals are concealed; real storage errors keep their server code.

The focused PostgreSQL inspection test verifies a successful response and
matching refusal bodies for hidden open calls, hidden closed calls and absent
IDs. The later batch under 10.2/20.9.1/38.3 covers caller lifetime, audit,
storage faults, timing-based nondisclosure and live retirement.

## Closing a call and the panel snapshot

```bash
curl -s -X POST "localhost:4310/v1/calls/call_0192…/close" \
  -H 'x-reasonbraid-principal: hpr_0192…'
```

The **initiator or the tenant owner** may close a call, and the choice is
audited. The initiator is the caller the call names **and** one that still holds
the invitation authority the call was opened under: the close re-runs the same
guarded `thread_invite` authorization the open ran, so an initiator whose grant
or boundary has been revoked since cannot close, and a caller who holds that
authority but did not open the call cannot either. Until `SIGNOFF-REPAIR.11.47`
the close compared names only; measured, an initiator whose grant was revoked
closed its call and wrote its panel. Closing one that is not `open` is refused as an invalid transition, and
an unknown call is `404`. Two closes at once are ordered: one snapshots the
panel and the other is refused the same way, never answered with a database
error.

Close now establishes visibility before returning call-state errors. A named
initiator, current local member or role with a durable offer already has a basis
to see the call; a foreign administrator can establish that basis through its
current `tenant_admin` admission. Visibility alone never grants close permission:
a local joiner receives `403` unless it is the qualified initiator or owner,
including when the call is already closed. Actual close admission precedes the
state check; eligible closers keep their `409` for a closed call. Previously a
closed call returned its state before checking permission.

A foreign or unknown caller with no visibility and no close authority receives
`404 not_found` with the absent-call message template for either an open or
closed call. For example, the same unrelated enrolled person closing a live call,
a closed call or an absent id receives `no call <submitted id>` in each case.
Preliminary retirement refusal is independent of target lookup; fresh binding/
retirement failures are also concealed from a hidden caller after guard waits.
Visible callers retain the existing caller-refusal family.

The authority guard set, row lock and panel transaction remain. An ordinary
hidden close denial can commit its denied admission, but creates no panel or
call-status effect. An authorized already-closed refusal commits no admission;
its tentative admissions are rolled back with that refusal. An ordinary denied
close can commit its denial regardless of call state. Close authority is
evaluated once per request that reaches it.
The focused live profiles collection now passes all188 controls, including
closing-principal retirement/guard ordering, storage rollback, eight-scope
success and nine-scope refusal. Its hidden nine-scope close requires the exact
404 absent-call response and proves no panel or call-status effect. The broader
public open/closed/absent visibility matrix and inspection controls remain in
the later verification batch; no timing-based nondisclosure claim follows from
this focused result. The complete checkpoint remains pending.

Closing **snapshots the selected panel**: the joiners, ranked, capped at
`max_participants` — together with the **selection explanation**, which carries
each panelist's stage-1 reasons and stage-2 features. The explanation is stored
with the panel, so why this panel was chosen survives the call.
Close admission uses a checked UTC sample after the call-row wait. The
candidate checks use a later sample, taken after the current scope check.

The panel is a record, not a seating: closing invites and seats no one. A
panelist takes part in the thread once it is invited like any participant
([explicit participants](cli.md)).

⛔ The snapshot is taken at close. Roles that join, change or become ineligible
afterwards do not alter it — that is what makes it a record rather than a view.

### What the panel is known to share

The close ranks the joiners with the [six features](profiles.md#matching-the-directory),
all weighted `1`, and it is the one surface that loads the **dependence
facts** the `diversity` feature needs. Each joiner has five, read at close:
`provider`, `model_family` and `harness` from the role's latest incarnation,
`owner` (the call's tenant), and `lineage`, which nothing declares yet.

**Only a fact known on both sides counts** (`SIGNOFF-REPAIR.5.1.3`). For each
of the five, a joiner that declares it is compared with the *other* joiners
that declare the **same** attribute, and scores `1 −` the share of them holding
its value. Every other attribute scores 0. The feature is the mean over all
five:

| Joiners | `diversity` of A |
| --- | --- |
| A `provider: openai`, B `provider: openai`, C `provider: anthropic` | provider shared by 1 of 2 → (1 − 0.5) / 5 = **0.1** |
| A `provider: openai`, B `provider: anthropic` | provider shared by none → 1 / 5 = **0.2** |
| A declares nothing | **0** — *none of the 5 dependence attributes is known for both this candidate and another (unknown contributes nothing)* |
| A `provider: x`, B `harness: x` | the provider meets no other provider → **0**; a provider is never compared with a harness |

Dividing by five, not by the facts a joiner happens to declare, is deliberate:
an undeclared fact scores exactly what a fact shared with everyone scores, so
**declaring less can never rank a joiner higher**. The explanation names every
attribute it compared and how many it could not.

The snapshot also stores one **dependence indicator** per attribute: the groups
of two or more panelists sharing a value, and how many declare nothing. The
wording separates the three cases:

```text
2 of 2 panel members share a provider with at least one other (1 overlap group)
no two panel members share a provider (it varies across the 2 that declare one); 1 of 3 do not declare one
no panel member declares a lineage, so nothing is known about it
```

These are **indicators, never an independence claim** (§10.4): they say what
the panel is known to share, not how likely its members are to fail together.

⚠️ Until that repair an absent fact read as variation. A joiner with no facts
scored the maximum diversity, `1.0`; leaving a shared provider undeclared hid
the overlap; an attribute nobody declared was reported as *varies across the
panel*; and a value was matched against all five of another joiner's facts,
so a provider named `x` counted as sharing with a harness named `x`.

**The minimum is a minimum on the selected panel** (`SIGNOFF-REPAIR.5.2.5`).
Eligibility is re-resolved at close against each joiner's current facts, and a
joiner who no longer satisfies the expression is dropped before ranking. The
close is then refused `409 invalid_transition` when fewer eligible joiners
remain than `min_participants`, naming both counts — *the panel needs at least
1 eligible joiners: 0 remain eligible of 1 who joined* — and the call stays
open. Until this repair the minimum counted who had said `join`, so a call
whose only joiner had since lost the required attestation closed with an empty
panel.

## Call writes and authority ordering

Each transition's call, response, offer or panel writes commit together
(`SIGNOFF-REPAIR.5.2.4`). Response retains its call, respondent and required
execution guards. Close retains its call and required candidate execution
guards, including the closing role's identity and retirement scopes. Both
acquire them before call-row locks and retain them through commit. The historical
closing-principal gap and the repair's qualification state are described below.

| Transition | What it holds | What that orders |
| --- | --- | --- |
| open | complete Shared guards for the target, principal and potential directory partners, then global-actor and target-tenant advisory locks, in that order | fresh authority, retirement and directory policy stay coordinated through atomic admission/call/offers or applicable refusal |
| respond | Shared authority guards for the call, respondent and required execution scopes, then a shared call-row lock | responses may run together; authority writers and close wait for earlier responses to commit |
| inspect (implementation-only) | Shared target and caller scopes, then a Shared call-row lock | owner permission and body reads keep caller lifetime through the transaction; native qualification remains pending |
| close | Exclusive authority guard for the call tenant, Shared guards for the closing principal and required origin/node tenants, then an exclusive call-row lock | local responses, retirement and authority writers are ordered before panel evaluation; a second close reads `closed` and receives `409`; panel and call status commit together |

Close performs its invitation and owner admission checks on the same guarded
connection. For a live principal that reaches these checks, their records survive
a minimum-participant or grant-authorization refusal. A post-wait retirement or
principal-binding refusal happens before those checks and adds no close
admissions. A storage failure rolls back the provisional admissions and panel
writes together. Close evaluates only local enrolled identities; a foreign
`join_request` never becomes a seat. A local imported role can still participate
using its origin node while the recruitment consent remains effective.

### Execution scopes and retrying a changed binding

One close supports **at most eight distinct tenant scopes**, including the
call's tenant and the closing role's identity/retirement scopes. This is a scope
bound, not a participant limit: with a local closer, ten local joiners
need one scope, and several origin-bound imports from one origin share that
origin's scope. An import executing locally needs no guard for its former
origin. A distinct foreign closing-principal tenant also consumes a scope;
the examples below assume its scope is already covered. For example, local
joiners executing on origin nodes in seven other
tenants need eight scopes and can close normally. Joiners executing on origin
nodes in eight other tenants need nine; authorized close returns:

```json
{"code":"invalid_command","message":"the call requires 9 tenant scopes; one close supports at most 8"}
```

That `400` keeps the call open and writes no panel. The caller's admission
records remain. It does not drop a participant to fit the scope bound, and an
unauthorized caller receives the ordinary `403` without the scope count.

The handler probes routing IDs before taking guards and rechecks them under
the acquired guards. If a newly joined origin-bound role requires a scope the
close did not acquire, it returns `409 invalid_transition`: *the call's
execution bindings changed; inspect the call before retrying*. The call stays
open without a panel. Inspect it, then send a new close explicitly; that request
discovers the complete current scope set. The server does not upgrade guards or
automatically retry a possibly uncertain commit.

R0724's ordinary PostgreSQL controls cover guard-before-row on success and minimum
refusal, direction writers, origin/node scopes, queued retirement and response,
scope bounds, changed routing, and storage-failure rollback. Six actual suites
passed all 179 tests: profiles 124 (107 existing plus 17 new), cards 12, federation 6,
MCP write 7, retirement 8 and authority 22, with zero failures, ignored or filtered
tests. Final strict all-target server lint passed, and fresh library verification
passed 293 tests with four declared default ignores (three schema writers and
one Git probe driven by its passing parent control). This closes
`PEER-COLLAB.4.3.2.2.2.3.9.2.2`; complete open coordination is qualified below. Namespace-aware
census controls also qualify the private delegates. Fixture checks retain only
the named persistent tenant coordination keys, and routing cleanup now includes
all conservatively reached evaluation tables. All 35 fixture plans pass; a fresh
routing/evaluation run passes all 8 tests and final strict server lint passes.

The Rust MCP response core also refuses a retired respondent before writing a
response. Its separate quota admission still counts the attempt; the control
observes one use and zero domain rows. That does not qualify MCP's proposal
path or a network transport. Proposal identity and retirement checks remain
owned by `.3.17`, and profile-write retirement ordering by `.3.15`.

The original close guard-before-row experiment can also be reconstructed
from authored source:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/recruitment_close_guard_recipe.py target/FRESH-close-guard/close.patch
```

The recipe restores the original observers, generates the exact historical diff
and verifies standalone apply/reverse/reapply identities under ignored storage.
Its receipt reports source reconstruction and mechanics only. A fresh
Rust/PostgreSQL result requires a separately owned native replay.

The original remote-join direction-revocation experiment also regenerates:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/recruitment_revocation_recipe.py target/FRESH-revocation/revocation.patch
```

Shared R0724 fixture source and three preserved original observer sections
reproduce the complete original diff against R0721. The recipe verifies six
standalone operations and both profiles source images. Its local receipt
qualifies source reconstruction and mechanics, with no new Rust/PostgreSQL run.

### Closing-principal retirement baseline

A role enrolled in B can legitimately close an A call when it is the named
initiator and A's trusted issuer has granted it ThreadInvite on the real thread.
Retiring it in B revokes B's grants and advances B's epoch. Its A-issued grant
can stay active, so the close must also coordinate the principal's liveness.

The R0733 baseline uses that real B initiator and a separate eligible A joiner.
It observes actual PostgreSQL blocker edges, consumes all holds and requests,
then checks stored grants, epochs, admissions, call status and panels:

| Request order | Actual unchanged-production result | Required result |
| --- | --- | --- |
| Live principal, one eligible joiner, minimum1 | Close200/one A panel; two close admissions | Passes |
| Live principal, one eligible joiner, minimum2 | Close409/open call/no panel; two close admissions | Passes |
| B retirement completes before the fresh close request | Close403/open call/no new admission | Passes |
| Close passes middleware and waits at A's guard; B retires before release | Close200/closed call/one A panel | Fresh retirement check must refuse403 |
| Close waits at its panel INSERT; B retirement starts | B retirement200 finishes while held; release closes200 | B retirement must wait for close's retained principal guard |

Both races leave A's grant active and A's epoch unchanged. B's own grant is
revoked, its epoch advances once, and allowed administrative admission and
applied retirement effect commit together. Successful close and minimum refusal
record the exact A invitation grant/boundary plus a denied owner check. The
opening invitation is a third record for the B actor in A.

Corrected actual profiles verification passes186 tests and fails exactly the
two desired race assertions, with zero compiler warnings, ignored or filtered
tests. All183 existing controls and three new positives pass. The root cause is
the omitted closing-principal tenant guard and post-wait retirement check; the
early middleware cannot fence a later retirement. P1 `.3.18.2` owns the bounded
repair. This records R0733 behavior; the working repair's qualification is below.

R0733 restored the temporary Rust byte-exact. Its original 20,854-byte diff
now regenerates from authored R0734 source:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/recruitment_close_retirement_recipe.py target/FRESH-close-retirement/retirement.patch
```

The recipe recovers all five original cases and explicit blocker assertions,
then verifies six complete source-tree states. The ignored receipt qualifies
source/mechanics without a new Rust/PostgreSQL run. Historical frozen inputs,
raw captures, native teardown and the first attempt's corrected fixture warning
are in
`docs/decisions/2026-10-06_close-can-commit-after-its-foreign-principal-is-retired.md`.
Replay instructions: `docs/tasks/artifacts/peer-collab/README.md`.

### Retained closing-principal coordination

Open and close now share the same private minimal identity/retirement routing.
Close unions those principal scopes with the call and candidate execution
scopes before acquiring the strongest guards in canonical order. It rechecks
the route and retirement after waits, before close admissions or panel effects.
The foreign principal's Shared guard stays held through commit, ordering its
tenant's exclusive retirement writer.

When candidate scopes exceed eight, the bounded refusal context retains the
call and principal scopes. It checks liveness and authority, records the two
applicable admissions, then returns the scope refusal without evaluating
uncovered candidates or storing a panel. A changed principal binding returns
409 for explicit inspection and retry; the server does not retry automatically.

Five ordinary controls carry the historical live, minimum, fresh-retired,
queued-retirement and earlier-close cases. The existing eight/nine-scope control
also holds an actual foreign closer's admission INSERT and requires retirement
to wait at that principal's guard through the 400 scope refusal. All188 profiles
and86 freshly executed adjacent PostgreSQL controls pass (274 total), with zero
failures, ignores, filters or compiler warnings. Strict all-target server lint
passes with `-D warnings`; library293 pass/four unchanged default ignores.
The raw outputs and frozen339 inputs/nine historical producers are preserved;
all native jobs are consumed and the test cluster is removed (`.3.18.2`, R0734).

| Order | Current close behavior |
| --- | --- |
| Live B initiator, eligible A joiner | 200, one A panel and two close admissions. |
| Live B initiator, insufficient panel | 409, open call/no panel, two close admissions. |
| B retires before a fresh close | 403 at the early HTTP gate, no new close admission. |
| Close waits at A's guard after middleware; B retirement completes first | 403 after the retained guard wait, no new close admission or panel. |
| Close already holds B's Shared guard | B retirement waits until close commits200/one A panel. |
| Authorized scope overflow with a B principal | 400/open/no panel/two close admissions; B retirement waits through refusal commit. |

The retained repair is recorded in
`docs/decisions/2026-10-06_close-retains-its-principals-retirement-coordination.md`.
It qualifies recruitment close; other writer families keep their own owners.

### Historical open baselines, before complete coordination

The following baselines describe restored R0724–R0728 production, before the
complete repair below. Their immutable producers preserve the actual failures;
they are not statements of current open behavior.

Open then used a separate invitation-admission transaction. Actual controls
on R0724 show either grant or parent-boundary revocation completing while an
earlier admitted open waits at its call INSERT. The source becomes revoked and
the epoch advances; releasing the INSERT then commits one call and one local
offer. Writer-first opens correctly refuse with no call/offers, and the live
positive succeeds. The actual profiles baseline passes 127 tests and fails
exactly the two desired-order assertions, with zero ignored or filtered tests
(`PEER-COLLAB.4.3.2.2.2.3.14.1`). These tests qualified the gap with production unchanged at that revision.
Complete retained open coordination is now qualified below (`.3.14.3`).

Directory expiry now has its own actual baseline on unchanged R0725 production
(`PEER-COLLAB.4.3.2.2.2.3.14.2.1`). Both finite directions are publicly proposed
and accepted. An ordinary network open waits on the exact opens advisory lock;
PostgreSQL witnesses its backend and BEGIN. A clock-only fixture moves one expiry
after that BEGIN, and the database clock passes it before the wait is released.
The open still commits one foreign offer and one local offer. Both directions
show this expired-consent effect because advertisement compares expiry to cached
`now()`, rather than time after the wait.

| Consent / call control | Local offers | Foreign offers after open |
| --- | --- | --- |
| Call tenant's direction expires during the witnessed wait | 1 | 1 — desired exclusion fails |
| Counterpart's direction expires during the witnessed wait | 1 | 1 — desired exclusion fails |
| Finite bilateral consent stays live through the wait | 1 | 1 |
| Either direction is already expired before network open | 1 | 0 |
| Tenant scope, with both foreign directions expired | 1 | 0 |

All six controls return200. The complete profiles baseline passes128 tests and
fails exactly the two desired-clock assertions, with zero ignored or filtered
tests; all124 existing controls pass. Its immutable producer is preserved and
the ordinary test sources restored exactly. This qualified the expiry gap. The separate public direction-order baseline
below also qualified its gap; `.3.14.3` subsequently repairs both with the
complete guard set and fresh time described below.
Directory visibility grants no local seat or card import.

### Directory revocation after a foreign subscriber is selected

In the R0726 baseline, a completed directory revocation did not fence an earlier
selected foreign offer from committing. Either administrator can revoke its own direction:

```text
POST /v1/federation-agreements/revoke
{"tenant_id":"ten_…","remote_tenant_id":"ten_…"}

200
{"revoked":1}
```

For example, open selects a matching subscriber in the counterpart tenant, then
waits before writing that subscriber's offer. The call tenant's administrator,
or the counterpart's administrator, revokes its direction and receives 200.
The direction is already revoked when the earlier open resumes and commits
both its local and foreign offers. The direction writer records an allowed
administrative admission and applied effect; it does not bump tenant epochs.

| Order / consent | Local offers | Foreign offers |
| --- | --- | --- |
| Open selects foreign subscriber, either public direction revoke completes, then open commits | 1 | 1 — desired writer-wait assertion fails |
| Either public direction is revoked before network open | 1 | 0 |
| Finite live consent, with the same selected-foreign-row wait | 1 | 1 |

The actual foreign-role-only pause witnesses selection after the directory
predicate, independently of local-row order. Both expiry windows stay live, so
this is a revocation-order result. Both jobs and fixture cleanup finish before
assertions. The full profiles baseline passes 127 controls and fails exactly the
two desired-wait assertions, with zero ignored or filtered tests; all 124 existing
controls and three positives pass. Original sources are restored and the exact
producer preserved (`PEER-COLLAB.4.3.2.2.2.3.14.2.2`). The baseline open transaction retained neither direction's authority guard
through its offers. The complete repair below retains both alongside invitation
admission, post-wait time and cross-tenant role-principal retirement. This recorded offer is no local seat.

### Retirement of a role using another tenant's grant

The trusted public Rust `reasonbraid_server::create_grant` service can issue an
A-tenant `ThreadInvite` grant for a real B-tenant role, under A's actual active
parent boundary and existing bounds. The subject's identity tenant is not an
issuance restriction. A subsequent ordinary HTTP open presenting B's role can
select that grant and open A's real thread:

```text
POST /v1/calls
principal: rol_B
{"tenant_id":"ten_A","thread_id":"thr_A","expression":{"scope":"tenant",...},...}

200
{"status":"open","offered_to":1,...}
```

This is trusted library issuance, which does not authenticate the issuer. It
makes no claim that an untrusted HTTP caller can issue the grant. The controls
enroll real identities and threads publicly and use no policy insertion SQL.

Public retirement in B revokes B's grants and certificates and advances B's
epoch, but the A grant remains active. A fresh request is refused by retirement
middleware. The baseline earlier request could still commit after retirement:

| Order | R0727 baseline result | Required ordering |
| --- | --- | --- |
| Live B role opens A's real thread | 200; call1/local offer1 under selected A grant | passes |
| B retirement completes before a fresh request | 403; no invitation admission/call/offer | passes |
| Earlier admitted open waits at call INSERT; B retirement completes; open resumes | 200; call1/local offer1 | retirement must wait for the earlier open |
| Open passes middleware and waits at A's guard; B retires before release | 200; new allowed invitation/call1/local offer1 | open must recheck retirement and refuse |

The actual128-test profiles baseline passes126 tests and fails exactly the two
desired-order assertions, with zero ignored or filtered tests. All124 existing
controls pass. Both finite grant windows remain live in the retirement cases;
B's retirement carries coupled allowed administrative admission/applied effect,
while A's grant stays active and its epoch unchanged. Actual PostgreSQL blockers
and queries establish both waits, and all jobs/holders/trigger cleanup finish
before assertions. Temporary sources are restored and the exact producer
preserved (`PEER-COLLAB.4.3.2.2.2.3.14.3.1`). The complete repair below retains
B's principal identity guard and freshly rechecks retirement alongside A's
authority, directory scopes/time and atomic effects. This records an offer,
with no automatic seat.

Closing-principal routing/retirement has its own qualified
[baseline](#closing-principal-retirement-baseline), with P1 repair owned by
`.3.18.2`. These open controls qualify the open path; the MCP interface has no
close tool.

### Complete bounded open coordination

An open first discovers minimal routing IDs under the target tenant A's guard.
For a network call, only A's own accepted, directory-enabled, unexpired
directions supply partner IDs. No foreign counterpart, profile or retirement
policy is evaluated during this read. A live potential partner counts even
when it has no matching subscriber or its counterpart is currently ineffective.
Historical revoked, disabled and expired own directions do not consume the bound. Tenant-scope calls need no directory
partner scopes.

The final transaction acquires the complete sorted Shared guard set for A,
the calling role's required identity/retirement scopes and potential partners,
then the opens advisory lock. It freshly checks principal binding and retirement,
selects and records invitation authority, and reads the own thread and its
initiating audience bound. Scope routing is sampled again after those waits.
The scope and authority checks use checked UTC from PostgreSQL. The server
samples its own UTC clock for the call's stored `advertises_at` just before
insertion. After inserting the call, it samples PostgreSQL again for both the
final scope check and offer selection. The call and offers use the same
connection and commit with admission.
The timing checks compare the stored grant, boundary or directory expiry with
the blocked transaction's start and the database clock before release. For
example, a grant that expires while open waits on the advisory lock yields
a denial with no call or offers.
Both contexts share one15s operation budget with5s lock/10s statement ceilings.

| Boundary | Response and committed evidence |
| --- | --- |
| Up to eight distinct required tenant scopes | acquire all; evaluate current policy and commit admission/call/offers together |
| More than eight current scopes after own authority and target validation | `400 invalid_command`; applicable admission remains, no call or partial offers |
| A newly required scope is uncovered before call writing | `409 invalid_transition`; applicable admission remains, no call/offers |
| A route becomes uncovered after call INSERT waits | `409 invalid_transition`; whole transaction rolls back, including provisional admission |
| Calling role retired before final admission | existing `403`; no allowed invitation or call/offers |
| Tenant or initiator cap reached | existing `429 storm_control`; admission and exactly one typed refusal commit together, no call/offers |
| Record/call/offer/refusal storage error | error; provisional records and effects roll back |
| Unconfirmed COMMIT | `500 commit_outcome_unconfirmed`; inspect state, no fabricated success or automatic retry |

For example, A plus seven live potential partner tenants uses eight scopes and
can open. A plus eight uses nine and answers:

```json
{"code":"invalid_command","message":"the call requires more than eight tenant scopes"}
```

That refusal never drops a partner to fit the bound or evaluates an uncovered
partner's policy. Own live invitation authority and target/audience/minimum
validation precede it: an unauthorized caller still receives `403`; a missing
or foreign thread still receives `404 scope_hidden`, even with nine directory
scopes. An existing unbounded initiating grant remains valid, while a missing
or foreign initiating grant receives the same tenant-binding `403` before
its audience is decoded.

A separate calling-role tenant counts as another key. If that tenant is already
a partner, it counts once. Ten matching local roles still need one key and
receive ten offers. An authorized role ID with a valid grant and no enrollment
route keeps its prior contract; open adds no enrollment prerequisite.

If nine initial scopes shrink to two while admission waits, the bounded refusal
context still lacks the live partner's guard. The response is409 rather than
stale400. Inspect the target and send a fresh request explicitly; it can then
acquire both keys and succeed. The same explicit retry applies to a new route
between routing and final acquisition. Open never upgrades guards or silently
retries a possibly uncertain operation.

Directory expiry uses fresh database time after the call INSERT wait. If either
direction expires during the wait, the matching local subscriber can still get
an offer while the foreign subscriber gets none. The same sample qualifies
current routes and bilateral expiry. Validity refers to that evaluation instant,
not to HTTP delivery or commit acknowledgment. Directory visibility remains
independent of recruitment consent; an offer grants no automatic seat or import.

The R0730 complete-open qualification passed179 tests (124 existing and55 new), with zero
failures, ignores, filters or warnings. Held public writer and clock controls,
principal and recipient retirement, scope/routing, own RLS/audience binding,
caps and immediate/deferred SQL faults qualify these behaviors. Canonical,
uppercase and compact thread spellings store and return the checked identity,
resolve the real own thread and retain a canonical storm-refusal target.
An actual non-superuser fixture verifies own projection and pooled claim reset;
it does not deploy the deferred production RLS profile (`SIGNOFF-REPAIR.11.67`).
At R0730, eight source-identical adjacent suites passed86, for265 qualified
PostgreSQL controls. Their reuse after the test-module-only correction is verified against
unchanged production/eight-target sources and compiler dependency files.
Strict all-target server lint passes with `-D warnings`; library verification
passes293 tests with four declared default ignores. Complete logs, frozen
inputs and native teardown are consumed under
`PEER-COLLAB.4.3.2.2.2.3.14.3.2.2`.

The original invitation-source revocation experiment regenerates from
authored fixture source:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/recruitment_admission_recipe.py target/FRESH-open-admission/admission.patch
```

It recreates the exact original two-file diff. Six standalone apply/reverse/
reapply operations verify complete source populations and bytes, including
support-module creation and deletion. The ignored receipt qualifies source
reconstruction and mechanics only; it does not repeat Rust/PostgreSQL results.

The finite directory-consent clock experiment regenerates its original six
controls and exact historical diff too:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/recruitment_clock_recipe.py target/FRESH-open-clock/clock.patch
```

It preserves the clock-only SQL exception and checks all six complete source-tree
states under ignored storage. Its receipt reports source reconstruction and
mechanics, with no new Rust/PostgreSQL qualification.

The selected foreign-offer direction experiment regenerates independently:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/recruitment_direction_recipe.py target/FRESH-open-direction/direction.patch
```

It preserves both public-writer ordering questions, all five tests, and the
writer-first zero-admission case. Exact raw/published diffs and six complete
source-tree states reproduce. This source/mechanical receipt adds no new
Rust/PostgreSQL qualification.

The trusted-service open role-retirement experiment also reconstructs from
its authored fixture:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/recruitment_open_retirement_recipe.py target/FRESH-open-retirement/retirement.patch
```

It preserves trusted grant issuance and four original tests, restoring the
original held-phase admission assertion. Exact raw/published diffs and all six
complete source-tree states reproduce without a new Rust/PostgreSQL result.

The original cross-tenant global actor-cap experiment regenerates as well:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/recruitment_actor_cap_recipe.py target/FRESH-actor-cap/actor.patch
```

It preserves the three original tests and order-independent last-slot assertion,
including the original appended module registration. The exact diff and all
six complete source-tree states reproduce without new Rust/PostgreSQL results.

The historical accepted-thread-spelling negative can be reconstructed from
its authored source without a stored patch:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/recruitment_identity_recipe.py target/FRESH-recruitment-identity/identity.patch
```

This regenerates the exact original diff and checks six standalone
apply/reverse/reapply steps plus both complete source identities under ignored
storage. Production files are untouched. The receipt qualifies source
reconstruction and mechanics; it does not repeat historical Rust/PostgreSQL
qualification.

Two transaction-scoped advisory locks serialize the counted sets: global actor
first, then target tenant. No call row stands for either entire open-call set;
commit or rollback releases both locks. Complete Shared authority guards precede
both locks, and their waits spend the same canonical transaction budget. Both
cap refusals write their storm record while retaining the final transaction,
rather than after releasing it. Shared principal guards order retirement.
Actor-first profiles qualification passes183 controls under
`PEER-COLLAB.4.3.2.2.2.3.14.4.2`; closing-principal retirement remains separately
owned by `PEER-COLLAB.4.3.2.2.2.3.18`.

Before this repair each transition was several statements on the connection
pool: two concurrent opens both counted under the cap and both landed; a join
that arrived during a close was recorded on a call whose panel it was not on;
and two concurrent closes both read `open`, so the second's panel insert raised
the panel table's primary key into a `500`. Each is now a control that runs
the two requests deterministically on either side of one write.

## A node initiating a thread itself

`POST /v1/threads/auto` is how a role starts work nobody asked it to start.

```bash
curl -s -X POST localhost:4310/v1/threads/auto \
  -H 'x-reasonbraid-principal: rol_0192…' \
  -H 'content-type: application/json' \
  -d '{
        "tenant_id": "ten_0192…",
        "idempotency_key": "init-4471-1",
        "subject": "retention dispute 4471",
        "objective": "decide whether the evidence may be deleted",
        "topics": ["retention", "evidence"],
        "confidentiality_class": "internal",
        "budget_amount": 5.0
      }'
```

Only an **enrolled role** may call it — a human principal is refused — and it
takes the **explicit `thread:create:auto` grant**. Holding the ordinary
thread-creation authority is not enough: initiating without being asked is a
separate permission.

**The grant's bounds are read from the grant that admitted the call**
(`SIGNOFF-REPAIR.11.4.7.2.1.5.3.2.3.2`) — the one the authorization record
names — never from the largest value across the role's grants. An expired or
not-yet-valid grant cannot admit, so it cannot raise a bound either. The bounds
a grant may carry, declared at enrollment ([authority](authority.md#enrollment-boundaries-and-grants)):

| bound | on the grant | how the initiation reads it |
| --- | --- | --- |
| spend | `spend_limits.amount` | `budget_amount` may not exceed it; a grant with no limit admits no budgeted initiation |
| topic | `auto_bounds.topics` | every declared topic must be in the list, **and** in the role's own `interests` — two declarations by two parties, both apply |
| depth | `auto_bounds.max_depth` | the deepest chain position admitted; absent means the site ceiling of 3 |
| rate | — | the role's `initiator` quota row (see below), not the grant |
| audience | `auto_bounds.audience` | `tenant` or `network`: the widest eligibility `scope` a call opened on the thread may target |
| side-effect | — | not yet carried: no verb attributes a side effect to a thread (`SIGNOFF-REPAIR.11.4.7.2.1.5.3.2.3.4`) |

`idempotency_key` names **this** initiation. Sending the same key again — a
retried delivery — returns the thread the first delivery created, marked
`"replayed": true`, and a refused initiation is replayed the same way. A new
initiation carries a new key. An empty key is refused (`400 invalid_command`),
because a shared key would make every later initiation a replay of the first —
which is exactly what happened until `SIGNOFF-REPAIR.5.2` was repaired.

Before the initiation lands, the server evaluates the wake checklist itself:

| Check | What it asks |
| --- | --- |
| topic gate | do the role's **declared interests** cover the `topics`, and does the admitting grant's `topics` bound, when it has one? |
| confidentiality match | does the role's clearance match `confidentiality_class`? |
| concurrency gate | has the role declared `concurrency: 0` — winding down, so it initiates nothing? |
| wake policy | is the role `manual_only` — woken by no delivery and never initiating on its own? |
| operating hours | is the PostgreSQL clock sample read with the role's profile inside the role's UTC `operating_hours` window? |
| spend bound | does `budget_amount` fit inside the **admitting** grant's `spend_limits`? |

⭐ **The checklist is evaluated server-side, before the thread exists.** A node
cannot assert that it passed; failing any check refuses the initiation rather
than creating a thread and stopping it afterwards. The three availability rows
are decided by the same evaluator that holds delivery to the node
([the wake gate](node-channel.md#the-wake-gate-three-declarations-hold-delivery)),
so a role that may not be woken may not wake itself either; the refusal is a
`403` whose message names the hold.

**What the thread keeps from the request** (`SIGNOFF-REPAIR.11.65`). The checks
judge the request, and the thread carries only what the thread model can hold:

- **The class, failing closed.** No `confidentiality_class`, or `general`, makes
  a `general` thread. Any other class the role declared, such as `internal` in
  the example above, makes it `confidential`, because a thread has no level
  between the two. A confidential thread's work needs an evaluator qualified
  for it, like any confidential thread's. Until that repair every automatic
  thread was `general`, whatever it declared. Measured: an initiation declaring
  `internal` produced a `general` thread.
- **The budget is a declaration, and the ceiling is the bound.** No ledger
  meters money, so `budget_amount` is checked against the admitting grant's
  `spend_limits.amount` and not carried. What bounds the thread's spending is
  its ceiling of calls, tokens and wall-clock seconds, the default ceiling for
  an automatic thread. An initiation without `budget_amount` skips that check
  and runs under the same ceiling.
- **Topics gate the initiation and are not stored.** Nothing reads a thread's
  topics after it exists.

⛔ **Replies do not inherit the permission.** A child thread needs its own
`thread:create:auto` grant, so one authorized initiation cannot become a tree of
unauthorized ones.

### How far a chain of initiations can go (`SIGNOFF-REPAIR.11.4.7.2.1.5.3.1`)

A role that starts a thread **because of** another thread names it:

```json
{ "tenant_id": "ten_…", "subject": "…", "objective": "…",
  "topics": ["retention"], "caused_by": "thr_…" }
```

The server records the new thread's place in the chain on the thread itself,
so `GET /v1/threads/{id}` shows it:

| field | meaning |
| --- | --- |
| `autonomous_depth` | 0 for a thread a person created; 1 for an initiation with no `caused_by`; otherwise one more than the cause's |
| `caused_by` | the thread named as the cause, or `null` |
| `autonomous_initiators` | every role that auto-initiated along the chain, this one included |
| `initiating_grant` | the grant that admitted this initiation, whose bounds calls on the thread honour; absent on a person's thread |

Three things are refused before anything is written:

| the initiation | answer |
| --- | --- |
| names a cause the role has not accepted participation in | `403` — a role cannot place itself in a chain it is not part of |
| comes from a role already on the chain | `429 storm_control` — *autonomous initiation cycle* (ROADMAP §10.7) |
| would be deeper than the ceiling in force — the admitting grant's `max_depth`, else **3** | `429 storm_control` — *autonomous initiation depth 4 exceeds the maximum of 3* |

⚠️ **Why this check came first.** Before it existed, the only thing stopping a
chain from running on (A starts a thread that wakes B, B starts one that wakes
C, and so on) was a defect: a role could auto-initiate only once per tenant,
because every later attempt replayed the first thread. That defect
(`SIGNOFF-REPAIR.5.2`) is repaired — the key is per initiation now — and the
repair landed together with the initiation quota below, so that at no point was
autonomous initiation bounded by nothing.

⚠️ **Causation is declared.** A role that names no cause starts a new chain at
depth 1, and the server cannot tell a genuinely spontaneous wake from an
omitted cause. What bounds how often a role may do that is the initiation quota
below. The maximum depth is a development-profile constant; §14.1 makes it a
budget dimension that a tenant profile will own.

### How often a role may initiate

Every role carries an **initiation quota** from the moment it is enrolled or
imported from a card: a windowed ceiling on `POST /v1/threads/auto`, the
`initiator` scope of the same usage-quota machinery that bounds invitations, MCP
writes and acquisitions (`SIGNOFF-REPAIR.11.4.7.2.1.5.3.2.1`, ROADMAP §11.5's
*rate* bound). The development default is 1000 initiations per hour per role —
the shape of the bound, not a measured figure.

| the initiation | answer |
| --- | --- |
| within the window's ceiling | `200`; one `use` is recorded against the role's quota |
| at the ceiling | `429 quota_exceeded` — *the quota is exhausted: 1000 uses within 3600s — the denial is recorded* |
| from a role with no `initiator` quota row | `503 quota_unconfigured` — the surface fails closed rather than admitting an unbounded role |

The check runs inside the creation's own transaction, after the idempotency
claim and the authorization: a replayed key consumes nothing, a refused grant
consumes nothing, and a recorded `use` always has a thread behind it. A refused
initiation is stored under its key like any other refusal, so redelivering it
replays the `429` without recording a second denial. A person's ordinary
`thread.create` is not counted — the bound is on autonomous initiation only.

The bound is a row in `usage_quotas`, like the other four scopes, and an
operator changes it there:

```sql
UPDATE usage_quotas SET ceiling = 60
 WHERE scope_kind = 'initiator' AND scope_id = 'rol_0192…';
```

Roles that existed before this bound received the default row when the server
was upgraded, so no role is left without one.

The initiator quota follows the same [rolling window rule](messages.md#records-for-a-refused-send)
as the sender quota. Its time comes from the guarded database sample taken
after the idempotency claim.
