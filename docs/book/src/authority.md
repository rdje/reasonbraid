# Authority

## In short

Nothing happens in ReasonBraid just because someone asked. Every principal has
an enrollment boundary, the outer limit of what it may ever be granted, and acts
through grants: what it may do, to what, and for how long. Each admitted command
leaves an authorization record, and authority can be revoked at once. This chapter
gives the rules and the administrative verbs; how the server enforces them inside
its transactions is [Annex C](annex-authority.md).

## The model, and where the code falls short of it

ReasonBraid's required model separates identity, enrollment boundaries and grants.
The development control API trusts the supplied principal header. A known identity
is not, by itself, authority to mutate a target.

The full source review found gaps between this contract and several current API
paths. [Current qualification and repairs](qualification-review.md) names those
limits and their repair owners. The description below distinguishes the existing
thread-command machinery from the selected administrative repair.

## Enrollment boundaries and grants

An enrollment boundary defines permitted actions, domains, risk, spend, delegation
and a validity window. A grant names a subject, action set, selector, validity
window and parent boundary, an optional spend limit (`{"amount": N}`, within the
boundary's ceiling) and — for `thread_create_auto` — optional typed **auto
bounds**: `topics` (the only topics an initiation may declare), `max_depth`
(the deepest chain position it may take, never above the site ceiling of 3) and
`audience` (`tenant` or `network`, the widest scope a call opened on an initiated
thread may target) — and, for a grant that creates threads, optional
**`decision_rule_constraints`**: the [decision rules](decision-rules.md) a thread
this subject creates may declare, by charter wire name, narrower than the
tenant's charter (`SIGNOFF-REPAIR.11.4.7.2.1.5.4.1`) — and, for any role, optional
**`conditions`** (`SIGNOFF-REPAIR.11.4.7.2.1.5.4.3`): §4.2's `conditions[]`, a
closed, typed vocabulary of facts every admission under the grant must satisfy
beyond its actions and window. The first member is
`{"kind": "within_hours", "window": "HH:MM-HH:MM"}` — the grant acts only inside a
daily UTC window, start inclusive, end exclusive, wrapping midnight. It uses
the same parser and accepted spellings as the profile's
[`operating_hours`](profiles.md#the-availability-block). An admission outside it is
denied *the grant's within_hours condition does not hold: 17:03 UTC is outside
`09:00-17:00`*. A condition is refused at issuance when it binds nothing (an
empty list) or cannot be read (a malformed window), and an unknown kind is
refused by the wire type. ⛔ A member of the vocabulary is a variant with an
evaluator, an issuance rule, a control and this paragraph, and nothing else
counts: a condition the admission cannot evaluate is not declared, because a
declared-and-unread field is the defect the vocabulary exists to prevent
(`docs/decisions/2026-09-23_a-grants-conditions-are-a-closed-typed-evaluable-vocabulary.md`).
The core evaluator checks the supplied grant against the supplied boundary and returns
an allowed or denied decision.

Bounds are declared where a role's actions are: in the enrollment body, the
development profile's issuer (`SIGNOFF-REPAIR.11.4.7.2.1.5.3.2.3.1`). A human's
dev grant carries none. What they may say is checked once, in the one path every
grant takes, and refused with the same `400 invalid_command` a boundary overrun
gets: bounds on a grant without the auto action, an empty topic list, a depth of
zero or above the ceiling. `GET /v1/admin/grants` lists a grant's `spend_limits`
and `auto_bounds` when it has them. How an initiation reads them is in
[recruitment](recruitment.md#a-node-initiating-a-thread-itself).

The supplied grant must name the supplied boundary and belong to the same tenant.
Its actions, risk, explicit spend limits, delegation flag and validity window must
fit the boundary. The evaluator also requires the grant's subject to match the
principal being evaluated (the delegated subject for the authority-source check).
The caller's own permission remains a separate check in delegated requests.

Validity windows are nonempty and include the start but exclude expiration:
`valid_from <= decision_time < expires_at`. A grant ending at 12:00:00 has no
authority at 12:00:00. An active status alone cannot extend that window.

Enrollment boundary and ordinary grant dates are written and read through the
shared UTC codec. PostgreSQL stores microsecond precision. A boundary submitted
with an expiry at `2027-09-01T00:00:00.987654321Z` has the stored expiry
`2027-09-01T00:00:00.987654Z`. The evaluator checks the decision instant and
the stored grant's window against the boundary it reads from storage. Grant
selection uses the exact stored start and the grant ID to continue through
pages, including when multiple candidates share a start time.

Issuing an enrollment boundary requires the stored expiry to follow the
stored start. For example, `2100-01-01T00:00:00.123456100Z` through
`2100-01-01T00:00:00.123456900Z` collapses to a single microsecond and is
refused before the active boundary slot is claimed. A window stored as
`.123456Z` through `.123457Z` is valid and may be scheduled in advance.
Historical inactive boundaries remain readable as evidence.

| Action | Supported target | Required selector coverage |
| --- | --- | --- |
| `thread_create`, `thread_create_auto`, `tenant_admin`, `message_send`, `message_handle` | Tenant | `tenant_wide` |
| `policy_version_register`, `policy_proposal_approve`, `policy_publication_write`, `policy_correction_record`, `deployment_target_register` | Tenant | `tenant_wide` |
| `thread_inspect` for listing all tenant threads | Tenant | `tenant_wide` |
| `thread_inspect` for one thread | Thread | `tenant_wide` or a set containing that thread |
| Invite, contribute, close, cancel, respond to an invitation, advance a round | Thread | `tenant_wide` or a set containing that thread |

### Explicit mailbox handling authority

`message_handle` is a recognized grant action with a tenant-only target and a
`tenant_wide` selector. It prepares the authority check for handling the
authenticated role's own mailbox. An explicit matching grant must fit its actual
live enrollment boundary, subject, tenant, validity window and conditions.
A thread target, a thread-set selector on a tenant target, or another tenant
does not supply that authority.

Handling and sending are separate actions:

- `["message_send"]` permits no mailbox handling.
- `["message_handle"]` grants no sending authority.
- `["message_handle", "message_send"]` supplies only the action part of mailbox
  admission. Source/binding, live lease, protected recipient policy, finite
  central/local allocations and original execution custody still need checks.

Neither `tenant_admin`, thread authority nor tenant membership implies handling.
Default enrollment boundaries and grants remain unchanged: roles retain
ordinary sending where their boundary permits it, while handling requires
explicit legitimate provisioning under
a boundary that already permits it. No stored or new default boundary is widened
by recognizing this action. Explicit additional grants and finite-policy
configuration are available through the public requests below; protected local
opt-in and authenticated execution retain their independent gates.

Its prepared administrative effect names the exact recipient role:

```json
{
  "kind": "mailbox_policy_provision",
  "recipient_role": "rol_00000000-0000-7000-8000-000000000031"
}
```

This closed data shape rejects a missing/null target, another identifier family,
extra fields and duplicate targets. The SQL effect vocabulary accepts it while
retaining every existing operation. An effect separately records `applied`,
`no_op` or `refused`; naming this operation installs no policy or grant.

Provisioning must keep the existing boundary intact. Tenant administration cannot
widen it, and standalone grant writers do not authenticate an issuer. The
[public additional Handle request](authority.md#public-additional-handle-grant-request)
uses current tenant administration and a site capability issued through the
protected operator APIs under a preexisting permitted parent. It does not implement a new
enrollment act or widen the default enrollment ceiling. Protected recipient
opt-in remains independent.

Focused pure controls cover the shared boundary rule, production evaluator and
actual default boundary constructor. Those pure controls do not establish a live
handling endpoint or runtime policy. The separate [mailbox integration](messages.md)
describes authenticated claims, allocation/ledger storage and fixed-profile
automatic execution with their actual qualification limits.

### Private finite mailbox policy configuration

The private policy service borrows the actual caller-owned guarded transaction.
It requires the target tenant's exclusive guard and every caller identity and
retirement scope. It checks current tenant-administrator authority before looking
up the recipient, locks the selected allocation, then rechecks the actual caller
and permission at advancing database time after waits. The tenant's existing live
enrollment boundary must already permit `message_handle`. Configuration grants no
handling or sending action and changes no enrollment boundary.

The caller separately supplies the recipient role, bounded administrative reason
and expected selected version. Configuration data has explicit finite counts:

```json
{
  "enabled": true,
  "total_dimensions": {"calls": 10, "input_tokens": 20000, "output_tokens": 20000, "wall_clock_seconds": 600},
  "per_attempt": {"calls": 1, "input_tokens": 2000, "output_tokens": 2000, "wall_clock_seconds": 60},
  "per_root": {"calls": 3, "input_tokens": 6000, "output_tokens": 6000, "wall_clock_seconds": 180},
  "max_reply_depth": 2,
  "max_concurrent": 1,
  "expires_at": "2026-11-01T00:00:00Z"
}
```

Every count is required; zero is a hard ceiling. The root must cover the attempt,
an attempt must allow a call and positive wall time, and concurrency is positive.
The service validates expiry at the database's stored precision against its
actual issuance time. Policy and allocation responses return their stored UTC
timestamps at microsecond precision, including a submitted expiry with a
finer fraction.

| Request and current state | Result |
| --- | --- |
| Expected version is absent and no policy history/allocation exists | Create the first immutable version and select it. |
| Expected version matches, configuration differs | Append the next version and advance the allocation; record Applied. |
| Expected version matches, configuration is already selected | Preserve version and timestamps; record NoOp under current admission. |
| Expected version differs, history is incomplete, recipient is missing/retired, or bounds fail | Record the admitted refusal; create no policy version. |
| Current administrator permission fails | Keep its denial audit, with no administrative effect or configuration. |
| Any storage/effect write fails | Roll back the whole caller transaction, including provisional policy/allocation changes. |

Disabling or reducing a total creates a new version. For example, setting every
total to zero prevents new spending while all prior known charges and unknown
holds stay counted. Root and recipient caps remain independent limits; a smaller
recipient total neither erases a root nor refunds its original command. Older
policy versions, command bindings and captured root ceilings remain unchanged.
After a lost response, inspect the selected version before another request;
the expected version is a comparison, never permission to overwrite any version.

Focused private controls cover actual administrative admission, version/NoOp/
conflict, rollback and final-effect faults, canonical expiry, an existing boundary
refusal and permission expiry during an observed guard wait. Their boundary setup
is controlled fixture data. Public configuration and selected inspection are
described below; additional grants have their own public request and
[`rb mailbox handle-grant`](cli.md#mailbox-administration). The
[policy CLI](cli.md#inspecting-and-configuring-a-finite-policy) exposes inspection
and explicit CAS configuration. Protected local opt-in and complete feature
verification remain separate work.

### Configuring a finite mailbox policy

`POST /v1/admin/mailbox/policies` applies an explicit configuration under the
caller's current tenant-administrator authority. The Human or Role principal
must be enrolled in the target tenant. The handler discovers the actual Role
enrollment/retirement scopes, retains the target exclusive guard and other
required shared scopes, and rechecks the caller under those guards. The existing
live enrollment boundary must already permit Handle. The configuration service
rechecks current administration after allocation waits before applying a change.

Read the selected policy first with the GET below. For a known unconfigured
recipient, `expected_version: null` (or an omitted expected version) means
create the first version. For a configured recipient, supply its selected
positive version. None never means overwrite whichever version is present.

```bash
curl -i -X POST "$RB_URL/v1/admin/mailbox/policies" \
  -H "x-reasonbraid-principal: $ADMIN_ID" \
  -H 'content-type: application/json' --data @- <<JSON
{
  "tenant_id": "$TENANT_ID",
  "recipient_role": "$RECIPIENT_ROLE_ID",
  "expected_version": null,
  "config": {
    "enabled": true,
    "total_dimensions": {"calls": 10, "input_tokens": 20000, "output_tokens": 20000, "wall_clock_seconds": 600},
    "per_attempt": {"calls": 1, "input_tokens": 2000, "output_tokens": 2000, "wall_clock_seconds": 60},
    "per_root": {"calls": 3, "input_tokens": 6000, "output_tokens": 6000, "wall_clock_seconds": 180},
    "max_reply_depth": 2,
    "max_concurrent": 1,
    "expires_at": "$POLICY_EXPIRES_AT"
  },
  "reason": "Explicit finite recipient configuration"
}
JSON
```

Every count, enabled flag, depth, concurrency and expiry is explicit. Zero total
is a hard ceiling; concurrency is positive, an attempt permits a call and
positive wall time, and root dimensions cover the attempt. Choose a future
RFC3339 expiry. The actual stored precision is canonicalized before validation
and comparison. A policy window does not extend a mandate or boundary window.

The confirmed response contains `tenant_id`, `recipient_role`, `outcome`, the full
stored `policy` and `allocation`, plus `x-reasonbraid-authorization`. A change
returns `201` with `outcome: "applied"`; exact selected configuration with a
matching expected version returns `200` with `outcome: "no_op"` and unchanged
version/timestamps. Policy, pointer, actual admission and administrative effect
commit together. A storage/effect failure rolls the whole transaction back and
advertises no provisional receipt.

For example, if version 7 is selected, change `expected_version` to `7` to append
version 8. Sending the old expectation after version 8 committed returns `409`.
After a lost response or `500 commit_outcome_unconfirmed`, GET the selected
version and configuration before another attempt. If the first creation
committed, sending `null` again is a conflict; reconcile against the returned
version and stored configuration. No request can silently replace history.

| HTTP result | Meaning |
| --- | --- |
| `201` / `200` | Applied new immutable version / selected configuration already matches. |
| `401 unauthenticated` | Missing or malformed development principal. |
| `403` | No own enrollment/current administration, a retired caller, or no current Handle-permitting parent. Early identity/liveness failures carry no fabricated receipt. |
| `404 not_found` | No recipient in this tenant; foreign and missing roles have the same answer. |
| `409 invalid_transition` | Stale expected version, incomplete history, retired recipient or changed caller bindings. |
| `400 invalid_command` | Invalid finite limits, expired window, nonpositive expected version, or malformed JSON syntax. |
| `422 invalid_command` | Wrong strict body/configuration shape, identifier family, missing required counts or zero concurrency. |
| `413` / `415 invalid_command` | Body too large or not declared JSON. |
| `500 dependency_unavailable` | Storage or final-effect failure with whole rollback. |
| `500 commit_outcome_unconfirmed` | Commit acknowledgment is uncertain; inspect before retrying. |

Reducing totals, setting them to zero or disabling a recipient appends a new
version and keeps prior versions, captured root ceilings, known charges and
unknown holds. Configuration creates no H or Send grant and changes no boundary,
spend-breaker state, provider authorization or protected host opt-in. The trusted
development principal model and full-feature verification limits remain in force.

### Inspecting the selected mailbox policy

`GET /v1/admin/mailbox/policies/{role_id}?tenant_id=…` returns the selected
immutable policy and allocation for one recipient. The caller must be enrolled
in that tenant and hold direct tenant-administrator inspection authority. It
uses the ordinary development principal header:

```bash
curl -i "$RB_URL/v1/admin/mailbox/policies/$RECIPIENT_ROLE_ID?tenant_id=$TENANT_ID" \
  -H "x-reasonbraid-principal: $HUMAN_ID"
```

The body contains `tenant_id`, `recipient_role`, `policy` and `allocation`.
When configured, `policy` includes the version, enabled flag, all finite resource
ceilings, depth/concurrency, stored issuance/expiry/creation times and original
authorization reference. `allocation` includes the same selected version and
its creation/update times. For a known recipient with no configuration:

```json
{
  "tenant_id": "ten_00000000-0000-7000-8000-000000000031",
  "recipient_role": "rol_00000000-0000-7000-8000-000000000032",
  "policy": null,
  "allocation": null
}
```

Null means that both history and allocation are absent. Incomplete or mismatched
history returns `500 dependency_unavailable`; it is never presented as an empty
configuration, a zero version or permission to repair. The read does not change
versions, grants, charges or unknown holds. An enabled flag or ceiling is stored
configuration, without a claim that execution is currently authorized or that
the ceiling is remaining capacity.

The existing named-inspection admission records the purpose
`{"kind":"mailbox_policy","recipient_role":"rol_…"}`. Its committed receipt
is returned in `x-reasonbraid-authorization`, including an admitted query that
later fails. The recipient's allocation, selected policy and latest history come
from one database statement snapshot after that admission. The admission guard
does not span the response query or serialize later revocation. Concurrent
configuration can advance after the returned snapshot; a configuration write
must compare its expected version again.

The existing frozen-boundary read exception applies: an otherwise eligible
unexpired direct tenant-wide administrator can inspect while the parent's
actual status is revoked or suspended. The audit preserves that actual status;
the read neither reactivates authority nor configures handling.

| HTTP result | Meaning |
| --- | --- |
| `200` | Selected policy/allocation, or both null for an unconfigured recipient. |
| `401 unauthenticated` | Missing or malformed development principal. |
| `403 unauthorized` | No own enrollment or eligible direct administrator inspection. Foreign and nonexistent tenants have the same early answer. |
| `404 not_found` | No recipient in the admitted tenant; a foreign role has the same answer. |
| `400 invalid_command` | Malformed role path, tenant query or an unknown query parameter. |
| `500 dependency_unavailable` | Query/decoding/incomplete-history failure; a committed inspection receipt remains available when admission succeeded. |

Focused controls cover selected typed data, empty and incomplete states, tenant/
role hiding, denial, strict input and an actual published boundary revocation
whose inspection records revoked provenance. Current API data is not G6
authentication, a new enrollment act, local opt-in or an execution owner.

### Additional Handle grants and request receipts

The explicit site capability `mailbox_handle_grant_issue` can be issued through
the protected deployment-operator boundary/grant APIs. Existing scopes receive
no upgrade. The private additional-grant writer requires an actual human enrolled
in the target tenant, that human's current specific site capability and current
tenant-administrator authority. The existing live enrollment boundary must
already permit handling. The public request is described below and finite-policy
configuration above. The CLI supports explicit additional Handle requests;
it also supports selected-policy inspection and finite CAS configuration.

Its administrative operation records the submitted request:

```json
{
  "kind": "mailbox_handle_grant_issue",
  "recipient_role": "rol_00000000-0000-7000-8000-000000000031",
  "request_id": "evt_00000000-0000-7000-8000-000000000041",
  "requested_expires_at": "2026-11-01T00:00:00.123456789Z"
}
```

Role and request identifiers retain their strict families, every field is
required, and unknown or duplicate fields refuse. `requested_expires_at` records
the submitted instant as an RFC 3339 string with its full precision. The
authorized grant's stored expiry in this example is
`2026-11-01T00:00:00.123456Z`.

Existing carried administrative-effect history holds the receipt. A partial
unique index permits one Applied effect per tenant/request for this operation.
Repeated NoOp or refused attempts remain separate history; another tenant can
use the same request identifier independently. The grant identifier derives from
tenant and request, so changing the recipient cannot create another grant under
the same original request. A refused attempt creates no Applied receipt.

After an Applied receipt exists, an eligible caller who retries the same
request ID with expiry `2026-11-01T00:00:00.123456790Z` receives a conflict.
Both times yield the same database microsecond, and reconciliation compares
the exact submitted instant.

The caller retains one target-exclusive tenant transaction. It prelocks the
original grant and Applied receipt before taking the site guard. After that wait,
the same advancing database instant governs current root and final tenant-admin
admission, grant start, tenant effect and site audit. Send authority does not
replace administration. A missing or retired recipient refuses. The caller must
commit before any returned grant or audit identifier is durable; any storage or
audit error requires whole-caller rollback. An unconfirmed commit must be
reconciled with the same request, never retried using a new request identifier.

New grants contain only `message_handle`, use the tenant-wide selector and are
nondelegable. They copy the existing parent's risk and spend ceilings, with no
automatic-initiation, decision-rule or condition block. The actual resolved
requesting human is the issuer. The submitted expiry is canonicalized to database
microseconds, must be future at admission and must not exceed the parent's expiry.
This grants no Send authority and installs no policy, budget, provider or local
host opt-in. A monetary parent ceiling is not converted into mailbox resource
units.

| Request state under current root/admin/parent admission | Result |
| --- | --- |
| No original grant or Applied receipt | Issue the finite grant and one Applied receipt atomically with its site audit. |
| Same issuer, recipient, submitted expiry and reason; complete matching original history | NoOp returns the stored grant without changing its window or status. |
| Existing request with a different issuer or specification | Refuse; no second grant or Applied receipt. |
| Original grant, Applied tenant effect, administrator admission, original parent or matching Applied site audit missing/inconsistent | Refuse incomplete history; no repair or reconstructed permission. |

Surviving NoOp tenant history or an original Applied site audit also prevents
the request from being treated as new when both its grant and original Applied
tenant receipt are missing. Those traces force refusal; they cannot restore
permission.

An expired or revoked original grant remains expired or revoked on exact replay.
NoOp is historical reconciliation, never renewal. Current root, administration,
recipient and parent checks still apply. Changing recipient policy totals or
issuing another mandate never clears existing charges or unknown holds.

Development enrollment and standalone grant writers retain their documented
deployer-trusted issuer model. The additional-grant service does not replace
ROADMAP §4.4's separate root-and-target enrollment act or qualify production
identity authentication (G6). It creates no execution owner. Focused native
controls exercise this composition. Public finite-policy configuration is
available above and through the policy CLI. Authenticated node/lease handling
and deferred full-feature verification remain separate.

### Public additional Handle grant request

`POST /v1/admin/mailbox/handle-grants` exposes the additional-grant service.
Present the requesting human through the ordinary development principal header;
the body has no issuer or action selector. The header remains trusted development
identity, with the same G6 limitation as the rest of the control API. A role
cannot issue this mandate, even if it holds tenant administration.

The human must already hold current tenant administration and the explicit
`mailbox_handle_grant_issue` site capability. Its root must have been issued
through the protected operator APIs. The target tenant's existing live enrollment
boundary must already permit Handle. This request cannot widen that boundary.

Choose one strict `evt_…` request identifier and retain the exact recipient,
submitted expiry and reason when reconciling a response:

```bash
curl -i -X POST "$RB_URL/v1/admin/mailbox/handle-grants" \
  -H "x-reasonbraid-principal: $HUMAN_ID" \
  -H 'content-type: application/json' --data @- <<JSON
{
  "tenant_id": "$TENANT_ID",
  "recipient_role": "$RECIPIENT_ROLE_ID",
  "request_id": "$HANDLE_REQUEST_ID",
  "requested_expires_at": "$HANDLE_EXPIRES_AT",
  "reason": "Explicit additional recipient Handle mandate"
}
JSON
```

`HANDLE_EXPIRES_AT` is an explicit future RFC3339 instant within the existing
parent window. The issued grant floors the expiry to a whole UTC microsecond.
An equivalent timestamp with a different UTC offset reconciles to the same
request. A changed fractional second conflicts on replay, even when both
fractions floor to the same stored expiry. For an eligible expiry,
`2030-01-02T10:00:00.123456123Z` and `2030-01-02T12:00:00.123456123+02:00`
reconcile to the same request and return `2030-01-02T10:00:00.123456Z` as the
stored expiry. Changing the final fractional digit to `4` conflicts.

The response contains `tenant_id`, `request_id`, `outcome` and the full stored typed
`grant`, including its actual issuer, H-only actions, nondelegability and window.
`outcome` is `issued` on creation and `existing` on exact reconciliation.

| HTTP result | Meaning |
| --- | --- |
| `201` | New grant, Applied tenant effect and site audit committed together. |
| `200` | Exact historical grant returned, with a new NoOp receipt; no renewal. |
| `400 invalid_command` | Malformed JSON syntax, or an invalid requested window after parsing. |
| `422 invalid_command` | Well-formed JSON with unknown/missing/mistyped fields, malformed identifiers or an invalid reason. Extra `issuer` or `actions` fields refuse. |
| `413` / `415 invalid_command` | Body too large or not declared JSON, using the ordinary control extractor. |
| `401 unauthenticated` | Missing or malformed development principal header. |
| `403 unauthorized` | A role/unknown or foreign human, missing current administration/site capability, or an existing parent that does not permit Handle. |
| `404 not_found` | No recipient in the admitted tenant; a foreign recipient has the same answer. |
| `409 invalid_transition` | Conflicting original request, incomplete history or retired recipient. |
| `500 dependency_unavailable` | Storage/audit failed; no successful grant receipt is advertised. |
| `500 commit_outcome_unconfirmed` | Commit acknowledgment is uncertain. Retain the same request specification and reconcile; do not issue a new request id to retry the grant. |

Confirmed domain responses carry `x-reasonbraid-authorization` and, when the site
gate ran, `x-reasonbraid-site-audit`. Early input/identity failures carry no
admission receipt. A failure or uncertain commit advertises no provisional
receipt. Audit identifiers refer to already committed rows when returned.

Focused live HTTP controls cover actual issuance/replay/conflict, strict input,
current-root refusal and final-audit failure with whole rollback and no receipts.
The pre-existing Handle parent in that fixture is controlled data; these checks
establish the additional-grant route, not a new root-and-target enrollment act,
production authentication, local host opt-in or automatic execution. Finite-policy
configuration is available above. The [Handle-grant CLI](cli.md#mailbox-administration)
submits the same explicit request once.
The [policy commands](cli.md#inspecting-and-configuring-a-finite-policy) provide
selected inspection and explicit finite CAS configuration independently.

### The administrative verbs

`tenant_admin` used to be the **only** administrative action, so a grant issued
to let someone record a policy correction equally let them register a deployment
target and publish. The five verbs above are narrower, one per governance
surface:

| Action | The surface it authorizes |
| --- | --- |
| `policy_version_register` | registering a policy version |
| `policy_proposal_approve` | approving a policy proposal |
| `policy_publication_write` | staging a publication and moving it through its states |
| `policy_correction_record` | recording a suspension, waiver, retraction or supersession |
| `deployment_target_register` | registering a deployment target |

**`tenant_admin` subsumes all five, and is retained rather than replaced.** A
boundary or grant that permits `tenant_admin` permits each of them — it was the
authority they were carved out of, so reading it that way grants nothing new. It
is also what makes the change safe for authority that already exists: a boundary
is stored as an array of action **names**, so no row written before these names
existed can contain them, and without the subsumption every already-enrolled
tenant would have lost these verbs the day they were added.

The subsumption runs **one way only**. A grant carrying `policy_correction_record`
does not cover `deployment_target_register`, or being narrow would buy nothing,
and `tenant_admin` does **not** reach the thread actions — an administrator is
not a contributor by construction.

⚠️ **A grant is narrowed by verb, not by object.** No selector can name a
publication, a correction or a deployment target: `tenant_wide` and a thread set
are the only two, and a thread set enumerates its objects when the grant is
issued — which cannot work for a publication that does not exist yet. So these
grants stay tenant-wide *over their objects* while being specific about *which
verb*. That residual is accepted rather than closed, and is recorded in
`docs/decisions/2026-09-15_the-action-set-extends-the-target-selector-does-not.md`.

**Each surface checks that the held grant covers its own verb.** Three things
are asked, and they are three different questions:

1. Is the grant **live** — active, inside its validity window, and issued under
   an enrollment boundary that is itself active and inside its window?
2. Is it **held** by the caller? Grant ids are derivable from a principal id, so
   naming one is not holding one.
3. Do its actions **cover** the verb being attempted?

| Surface | Action it requires |
| --- | --- |
| `POST /v1/policies` | `policy_version_register` |
| `POST /v1/policy-approvals` | `policy_proposal_approve` |
| the four `/v1/policy-publications` verbs | `policy_publication_write` |
| `POST /v1/policy-corrections` | `policy_correction_record` |
| `POST /v1/deployment-targets` | `deployment_target_register` |

A grant carrying only `tenant_admin` passes all five, by the subsumption above —
which is what keeps authority issued before these names existed working
unchanged.

⚠️ **Until `SIGNOFF-REPAIR.11.55` the first question read the grant alone.** A
grant whose boundary had been revoked, had expired or had not begun still proved
all five surfaces and policy resolution, while the guarded evaluator the thread
and administration routes use refused it. Measured before the repair: after the
tenant owner revoked its boundary, an approval citing a grant under it was
accepted and recorded. The boundary is now part of liveness everywhere, so a
revoked boundary freezes these verbs as it freezes every other administrative
write.

⚠️ **One site asks only about liveness, and deliberately.** Policy resolution
checks that every *loaded* policy's owning authority still stands. That is a
question about a stored row, not about a caller attempting a verb, so there is
no verb to cover and none is required.

**Registering a policy version asks all three.** The registrar must hold the
grant it names as the policy's owner (`SIGNOFF-REPAIR.9.1.2`), and a policy owned
by another authority is registered by that authority's holder
(`docs/decisions/2026-09-25_a-policy-registrar-holds-the-authority-it-names.md`).
This page said the question was still open until 2026-09-28, three days after
it was settled.

For example, an inspection grant selecting only thread A can inspect A but cannot
list every thread in the tenant. Adding `tenant_admin` to that thread-scoped grant
does not grant tenant-wide administration. A tenant-wide selector still cannot
cross the grant's tenant boundary.

These evaluation corrections are implemented under `SIGNOFF-REPAIR.3.3.2`;
51 core unit + 3 subject tests, all six evaluator controls, 32 live authority/command API
tests and strict core/server lint pass. The owned verification cluster stopped
and was removed. Normal command candidate loading is verified under `.3.3.3.1`: all 37 live
authority/command API tests, six evaluator controls and strict focused lint pass. It reads active grants in pages of 32 rows, ordered by
newest validity start and then bytewise grant ID. Each later page resumes from
the preceding page's last stored UTC start and grant ID. Each candidate is
checked against its own parent. The first usable grant wins, and an older grant
can still apply if a newer one is future-dated, expired or narrower. Requested
delegation scope is part of selecting the delegated source, and the caller
still needs its own usable grant.
There is no arbitrary total candidate cutoff; page size bounds buffered row count.

If no candidate is usable, the audit references the first refused candidate and
its actual parent. If the authority source has no candidate, both references are
absent and the policy version is `no-policy`; a delegated denial cannot borrow
the caller's grant. An unreadable candidate or parent returns a storage error,
including when a validity bound falls outside ReasonBraid's UTC calendar.
That selection repair retained the audit schema. The later
evaluation-provenance field is described below. The digest input format
remains unchanged. These lookups do not establish transaction-wide revocation ordering.

The separate frozen-tenant administrative read path now uses the same candidate
selection with a boundary-status exception described below. Under `.3.3.3.2.1`,
all 40 live authority/command API tests, ten pure controls and strict focused lint
pass; all results are consumed and the owned cluster removed. The seven original
reads and the exact tenant-scoped receipt lookup now commit inspection admissions
and expose receipts as described below. Delegation depth, consent and cached-decision freshness remain `.3.4`;
tenant authority/effect transaction ordering remains `.3.3.4`.

## Removing a participant

`thread.remove_participant` requires `tenant_admin` on the tenant with a
`tenant_wide` selector, even though its effect changes one thread. The HTTP
handler now constructs that tenant target. Previously it supplied a thread target,
so the stricter evaluator rejected even an eligible administrator with 403.
The evaluator's action/target restriction remains intact.

For example, direct removal through the existing CLI is:

```bash
rb thread remove-participant --thread "$THREAD_ID" --participant "$ROLE_ID" --as organizer
```

The server still locks and selects the aggregate by both tenant and thread ID.
Authority in tenant A cannot remove a participant from tenant B's thread. A
thread-only grant containing `tenant_admin` is insufficient; so are missing action,
revoked/expired/future grants and suspended/revoked parent boundaries. A delegated
caller cannot borrow authority it lacks, and thread-only delegated scope cannot
cover tenant administration.

| Request outcome | Result and durable evidence |
| --- | --- |
| Eligible administrator, matching tenant/thread and removable participant | 200, revoked participant state, removal event and a tenant-target administrative allowance. |
| Authority or requested delegation scope is insufficient | 403, one tenant-target denial; domain, queue, budget and quota-event rows remain unchanged. |
| Eligible tenant administrator names a thread outside that tenant | 404; domain rows stay unchanged and the provisional admission rolls back. |
| Same key replays an already committed denial | The original refusal remains the result; restoring authority does not reinterpret that past request. Use a fresh key for new intent. |

The existing accepted-participant lifecycle and new live HTTP controls qualify
this target mapping. Concurrent authority/effect ordering and broader delegated
consent/depth remain `.3.3.4.4`/`.3.4`. The CLI companion `.11.4.3.1.2.10` now
requests tenant-wide delegation for removal only. Ordinary existing-thread verbs
retain single-thread scope; both caller and source authority are still required.
Direct HTTP/CLI requests do not carry that delegation context. Evidence:
`docs/tasks/artifacts/signoff_review/participant-removal-authority.md` and
`docs/tasks/artifacts/signoff_review/cli-removal-delegation.md`.

## Grant creation failures

Grant creation distinguishes a missing parent, a structural ceiling violation and
unavailable or malformed storage. A database failure does not prove that a grant
exceeds its boundary. Enrollment and card import use these outcomes:

| Condition | HTTP result | Effect |
| --- | --- | --- |
| The requested role actions exceed the actual parent ceiling | 400 `invalid_command`, with the enrollment/import violation details | No grant or enrollment/import effect from that refusal. |
| The named parent is missing, or no active enrollment boundary exists | 400 `invalid_command`, identifying the missing authority | No new grant. |
| A grant INSERT fails, or the stored boundary cannot be decoded | 500 `dependency_unavailable`, `internal server error` | The request refuses; internal storage details stay out of the response. |
| The boundary and requested grant are valid and storage succeeds | Existing successful enrollment/import response | The normal successful path continues. |

For example, an enrollment INSERT failure returns:

```json
{"code":"dependency_unavailable","message":"internal server error"}
```

It no longer says that the grant exceeds its boundary. An active boundary with
malformed stored actions produces the same safe error instead of dropping the HTTP
connection through a handler panic. Correcting the storage fault permits a fresh
request; this error classification does not introduce automatic retries.

**Rust API migration:** `create_grant` now returns `Result<(), GrantCreateError>`.
Code that accessed `error.violations` must first match
`GrantCreateError::Refused(refusal)` and then inspect `refusal.violations`.
`GrantRefused` remains exported for actual structural ceiling failures.

```rust
use reasonbraid_server::{create_grant, GrantCreateError};

// Within an async caller, with an owned pool and a candidate AuthorityGrant:
match create_grant(&pool, &candidate).await {
    Ok(()) => { /* the repository call succeeded */ }
    Err(GrantCreateError::Refused(refusal)) => {
        for violation in refusal.violations {
            eprintln!("{violation}");
        }
    }
    Err(GrantCreateError::MissingBoundary { boundary_id }) => {
        eprintln!("missing parent: {boundary_id}");
    }
    Err(GrantCreateError::Storage(error)) => {
        // Preserve diagnostics in the trusted caller; do not return them over HTTP.
        eprintln!("storage unavailable: {error}");
    }
    Err(error) => {
        // The enum is non-exhaustive; handle future failures without claiming success.
        eprintln!("grant creation failed: {error}");
    }
}
```

Storage failures also retain the original SQLx error through
`std::error::Error::source`, including unique violations, closed pools and malformed
data. Missing parents are a distinct outcome, with no invented structural
violation or SQL unavailability cause.

All 56 live authority/HTTP/card controls and focused strict lint pass under
`SIGNOFF-REPAIR.3.3.4.3.1`; all results and shutdown are consumed, and the four
owned verification clusters are absent.

The matched grant-insertion fault controls check complete enrollment/import table
snapshots and recovery. They do not by themselves establish atomicity for every
later card-import step; that came with `SIGNOFF-REPAIR.3.3.4.11`, whose atomic import
(`.3.3.4.11.3`) landed with the rest of that leaf.
Standalone writers, development enrollment, and card import all apply the
[guarded issuance-time parent check](annex-authority.md#standalone-issuance-and-status-services).
When development enrollment creates a tenant, its initial boundary starts at
the guarded PostgreSQL evaluation time and expires 365 days later. The
boundary retains the fractional part of that timestamp.

## Subject JSON and delegation inputs

Core authority payloads represent the subject explicitly. For example:

```json
{"kind":"human","id":"hpr_00000000-0000-7000-8000-000000000001"}
```

```json
{"kind":"role","id":"rol_00000000-0000-7000-8000-000000000001"}
```

The kind must match the typed ID prefix. Missing, duplicate or unknown fields,
unknown kinds, malformed IDs, bare strings and arrays are rejected. Object field
order does not matter. This representation applies to a core grant's `subject`,
a delegated authorization record's `subject`, and core delegation constraints'
`on_behalf_of`. The correction under `SIGNOFF-REPAIR.3.3.1` passes the core tests,
including direct/enclosing payloads and invalid input. All 40 live
authority/command API/site-receipt compatibility controls pass. The old serialization failure is reproduced.

The existing public command envelope remains a separate compatibility contract:

```json
{
  "authority_context": {
    "on_behalf_of": "rol_00000000-0000-7000-8000-000000000001",
    "purpose": "delegated contribution",
    "scope": {"kind":"tenant_wide"}
  }
}
```

This is a fragment of a command, not a complete command or a capability grant.
The HTTP/MCP principal input also remains a prefixed string. Database records
retain separate `subject_kind` and `subject_id` columns; no migration or automatic
new authority follows from the core JSON correction. Site issuance already uses
the explicit kind/id form described in [site authority](site-authority.md).

The development choice remains delegation through the command envelope. The old
ADR-009 test added 64 to a hand-built JSON length; it did not measure a token
implementation or multi-hop depths. Its size-advantage claim is withdrawn. The
replacement control uses the actual public envelope type, and `.3.4` owns a real
comparison before any comparative claim is restored.

## Thread commands and audit

Thread creation targets a tenant. Invitation, contribution, close, cancel,
invitation-response and round-advancement actions target a thread. Inspection
supports either a selected thread or the tenant-wide listing described above. The normal command path
combines authorization with state, event, idempotency and outbox writes in a
PostgreSQL transaction. Rejected commands preserve their rejection/audit according
to that path's transaction handling. Exact committed replays preserve historical
results; they are not a fresh authorization to mutate another target.

The authorization record contains:

```text
record_id · tenant · actor · delegated subject · boundary · grant
action · target · decision · reason · policy_digest · policy_version · time
```

The current digest covers selected identifiers and decision fields. It is not a
content digest of every field of the boundary and grant. The review must reconcile
that limitation with any stronger policy-binding claim. Administrative handlers do
not all use the thread-command transaction; their audit and revocation serialization
are explicit corrective work, not guarantees inferred from the command core.

### PostgreSQL outbox leases

The Server's Rust API accepts a shared UTC instant for both `claim_ready`
and `complete`. A claim takes a `time::SignedDuration` and uses the caller's
instant to evaluate eligibility and establish the lease deadline. It selects
ready rows under row locks and assigns each claim a new fencing token.
`deliver` inserts at most one sink row for each event ID. `complete` returns
`LeaseLost` when the token changed or when the supplied instant reaches the
stored deadline. A later owner can claim the same event and replay delivery.

```rust
use reasonbraid_core::UtcTimestamp;
use reasonbraid_server::{claim_ready, complete, deliver};

let rows = claim_ready(
    pool, "worker-1", UtcTimestamp::now(), time::SignedDuration::seconds(60), 1,
).await?;
if let Some(row) = rows.first() {
    deliver(pool, &row.event_id, row.outbox_id).await?;
    let completion = complete(pool, row.outbox_id, &row.lease_token, UtcTimestamp::now()).await?;
    println!("{completion:?}");
}
```

PostgreSQL stores these dates as signed whole microseconds from
`2000-01-01T00:00:00Z`. The driver keeps the existing rounding toward zero.
A computed deadline of `1999-12-31T23:59:59.999998499Z` therefore stores as
`1999-12-31T23:59:59.999999Z`. Lease comparisons use the same stored precision.
A deadline outside the supported UTC calendar returns an invalid-argument error
before the claim changes any row.

## Administrative authority

The prepared `mailbox_saved_answer_adjudicate` effect targets a strict original
report event and retains the distinction between admission and final outcome.
Migration0139 adds only its stored kind; actual mailbox adjudication admission
and publication are still being implemented. It grants no `MessageSend`, changes
no unknown hold and creates no new route. The [mailbox correction contract](messages.md#prepared-saved-answer-administrative-effect)
shows its data shape and remaining gates.

The private saved-answer admission service now evaluates the actual current
principal on the retained guarded transaction after original-row waits. Its
result is an admission snapshot; atomic mailbox publication and final permission
checks after all publication waits remain separate work. It uses ordinary
boundary-checked tenant administration, with no frozen-boundary read exception.

Tenant administration is intended to remain tenant-scoped. The approved frozen
boundary carve-out allows an otherwise eligible tenant administrator to inspect its
own tenant after boundary revocation. It does not grant authority over other tenants.

The exception ignores **only the actual boundary's status** (active, suspended or
revoked). The direct caller still needs an active tenant_admin grant selecting
the whole tenant, bound to that parent and tenant and within every parent ceiling.
Both windows must be nonempty and currently valid: the start is inclusive and
expiration is exclusive. Revoking the grant, expiring either window or narrowing
the parent below the grant removes eligibility. No delegation enters this path.

The named GET routes below use the exception. Each takes the tenant explicitly
as `?tenant_id=…`, and the caller must hold tenant administration over that
tenant.

| Route | Own-tenant inspection |
| --- | --- |
| `GET /v1/admin/nodes/presence` | Known nodes and derived presence, each with its undelivered backlog against the cap ([node channel](node-channel.md#the-offline-backlog-is-capped)), its region, and whether the route from the site's home region to it is open ([site authority](site-authority.md)) |
| `GET /v1/admin/nodes/ambiguous-attempts` | Open ambiguous attempts the tenant's nodes reported, with the safe resolution actions and any operator verdict awaiting the node ([node channel](node-channel.md#ambiguous-attempts-on-the-operator-surface)); `POST /v1/admin/nodes/ambiguous-attempts/adjudicate` records a verdict ([an operator adjudicates](node-channel.md#an-operator-adjudicates-signoff-repair11472155)) |
| `GET /v1/admin/resolution-refusals` | Refused resource resolutions, newest first, with the words each caller was given ([deployment](evidence-rules.md#every-refused-resolution-is-recorded-and-an-operator-can-list-them)) |
| `GET /v1/admin/storm-refusals` | Every `429 storm_control` this tenant's callers were answered, newest first, with the control, its limit, the initiator and the thread named ([recruitment](recruitment.md#every-storm-control-refusal-is-recorded-and-an-operator-can-list-them)) |
| `GET /v1/admin/incidents` | Active incidents — open `incident_review` threads, oldest first ([deployment](deployment.md)) |
| `GET /v1/admin/grants` | Grant inventory and status |
| `GET /v1/admin/mailbox/policies/{role_id}` | One recipient's selected finite policy/allocation or explicit unconfigured state; [inspection contract](authority.md#inspecting-the-selected-mailbox-policy) |
| `GET /v1/admin/boundaries` | Enrollment boundaries and status |
| `GET /v1/admin/incarnations` | Recorded role incarnations — the §8.1 facts each enrolled role node declared, and `node_id`, the node instance each ran on ([why that is the binding](node-channel.md#the-node-a-role-runs-on-is-a-ledger-fact)) |
| `GET /v1/admin/runs` | Recorded runs — each links its attempt to the role's incarnation current when the result was folded. A result does not say which incarnation ran it, so one delivered after a re-enrollment is linked to the new incarnation (`SIGNOFF-REPAIR.11.48`; exact attribution is `.11.48.1`, deferred) |
| `GET /v1/admin/breakers` | Spend-breaker state |
| `GET /v1/admin/usage` | Combined thread/mailbox holds, known charges and overrun; thread denial rows/per-thread breakdown; independent mailbox reported sums and reported/unreported counts |
| `GET /v1/admin/authorization-records/{record_id}` | One known authorization record in this tenant |

Each takes `?tenant_id=ten_…`; the seven original routes retain their response
shapes, and the new exact lookup is described below. For example,
after freezing Alice's boundary, Alice can still call
`GET /v1/admin/boundaries?tenant_id=ten_…` with a structurally valid unexpired
grant. A grant limited to one thread cannot list these tenant-wide inventories.
A newer future-dated grant does not hide Alice's eligible older grant. Bob's
administrator grant in another tenant cannot inspect Alice's inventory.

The grant and boundary inventories list the newest `valid_from` first.
Each `valid_from` and `expires_at` is the stored UTC time with PostgreSQL's
microsecond precision and an explicit `+00:00` offset.
Incarnations are ordered by `valid_from` descending. Their `valid_from`
and `valid_to` fields use that same date format and return JSON `null` for
a missing bound. Runs are ordered by `created_at` descending and display that
date with the same precision and offset.

Each attributable allow or authority denial commits a `tenant_admin_inspection`
record before returning protected data. The record keeps the actual selected
parent status and grant scope, so a read allowed under a revoked parent remains
distinguishable from ordinary boundary-checked admission.

That record is evidence, so the admission takes the tenant's **shared authority
guard** before reading any authority row, and its decision time is database time
sampled **after** that wait. A revocation holds the guard exclusively, so it
fences every admission that has not already selected its evidence; admissions
never fence each other. Without it, the selected parent's status and the grant's
selector could be read either side of the writer that changes them, and the
record would carry a mixture.

The same applies to the ordinary standalone admission — thread inspection,
node-token issuance, automatic thread creation, recruitment calls and every
`tenant_admin` gate — which now authorizes through the guarded entry point.
Guarded callers pass the evaluated `UtcTimestamp` to the transactional
authorizer. The standalone Rust `authorize` API takes a caller-supplied
`UtcTimestamp` without acquiring a guard. Use `UtcTimestamp::now()` for the
current time or parse an explicit RFC 3339 instant. Live HTTP requests use
their guarded entry points.
`AuthorizationOutcome::Allowed` carries the full evaluation time in its
`UtcTimestamp` field `decided_at`. Reading its durable receipt returns the
timestamp at PostgreSQL's microsecond precision.
For example, reading a receipt for an evaluation at
`2026-02-04T06:05:10.123456789Z` returns `2026-02-04T06:05:10.123456Z`.

| Order | Result |
| --- | --- |
| A revocation holds the exclusive guard when a read arrives | The read waits, then admits against the authority as it then stands. |
| Authority ends while a read waits | The post-wait database time sees it ended; the read is refused 403. |
| A boundary is frozen while a read waits | The read is still ADMITTED — the carve-out ignores boundary status, and the ordering does not change that. |
| Two reads in the same tenant | Both hold the shared guard; neither blocks the other. |

The response queries still run after the admission commits, so a receipt proves
admission and not a shared snapshot or delivery.

Use `curl -i` to retain the receipt, for example:

```bash
curl -i "$RB_URL/v1/admin/grants?tenant_id=$TENANT_ID" \
  -H "x-reasonbraid-principal: $PRINCIPAL_ID"
```

Both successful reads and authority denials carry
`x-reasonbraid-authorization: authz_…`, naming their committed admission. Successful
JSON bodies retain their existing shape. A denied read remains HTTP 403 with code
`unauthorized`, and its message also names the record. These are trusted dev-profile
principal headers; they do not establish Internet authentication.

| Failure point | Response and receipt |
| --- | --- |
| Request/principal extraction | Existing extraction refusal; no admission receipt. |
| Authority selection or audit persistence | HTTP 500 `dependency_unavailable`; no protected response or unconfirmed receipt. |
| Response query after the admission commits | HTTP 500 `dependency_unavailable` with the real committed admission receipt. |

The response queries run after the admission transaction commits. A receipt proves
that admission was recorded; it does not promise a shared response snapshot,
revocation serialization or delivery of the response. Under
`SIGNOFF-REPAIR.3.3.3.2.2.2`, 45 live authority/API tests, ten pure evaluator tests
and strict lint pass, including all seven routes, human/role admissions, denials,
audit-insert failure and a later query failure with recovery. All results and
owned-cluster shutdown are consumed. Thread/audit inspection, cross-domain
receipts and process metrics retain their separate gates; the exception does not
extend to them or to site registries.

### Read an authorization receipt

An eligible tenant administrator can retrieve a known own-tenant authorization
record, including a denial or a record made before provenance was recorded:

```bash
curl -i "$RB_URL/v1/admin/authorization-records/$RECORD_ID?tenant_id=$TENANT_ID" \
  -H "x-reasonbraid-principal: $PRINCIPAL_ID"
```

Set `RECORD_ID` to the complete `authz_…` value from an earlier receipt. A successful
response contains `tenant_id` and `authorization`, the complete canonical record.
The lookup preserves its record ID, actor, delegated subject, actual source
references, action, target, decision/reason, evaluation, policy digest/version
and decision time. The `decided_at` field uses UTC and retains the fraction
stored by PostgreSQL, for example `2026-02-04T06:05:10.123456Z`.
Historical `evaluation.kind` remains `legacy_unspecified`.

| Location | Meaning |
| --- | --- |
| Response body `authorization.record_id` | The record requested in the URL. |
| Response body `authorization.decision` | That earlier request's decision, which can be denied even when this lookup succeeds. |
| Response header `x-reasonbraid-authorization` | A new admission for this lookup. |
| New admission's `evaluation.inspection` | `{"kind":"authorization_record","record_id":"authz_…"}` naming the requested record. |

Each lookup creates one new admission. It returns the requested evidence without
automatically fetching the new admission; inspecting that separate receipt takes
another explicit request. The same grant/parent/tenant/scope/window checks apply
to direct human and role administrators, including the boundary-status exception.
Possessing a receipt ID alone grants no access to its tenant.

| Request outcome | Response |
| --- | --- |
| Eligible administrator, known record in the requested tenant | HTTP 200, complete record and a new admission receipt. |
| Eligible administrator, absent or foreign record ID | Identical HTTP 404 `not_found`, message `authorization record not found`, with its new admission receipt. |
| Ineligible principal for the requested tenant | HTTP 403 and a committed denial receipt before evidence lookup. |
| Malformed own-tenant record, including an out-of-calendar timestamp | Safe HTTP 500 `dependency_unavailable` with the lookup's committed admission receipt. |
| Malformed record/tenant ID, unknown or duplicate query field | HTTP 400 extraction refusal without an admission receipt. |

Tenant and record ID are filtered together before decoding. Even malformed foreign
evidence has the same missing-record response. Failed audit persistence uses the
same no-data/no-unconfirmed-receipt rule as the other seven reads. This endpoint
retrieves one ID; it adds no list, pagination or query language. The `rb` CLI has no
receipt command yet; use the HTTP call above. Admission remains separate from
response delivery and revocation serialization. Under
`SIGNOFF-REPAIR.3.3.3.2.2.3`, 18 live authority tests and 30 HTTP tests pass;
the final HTTP rerun also verifies retrieval of an outsider's denied attempt by
the tenant administrator. Strict lint passes, all results are consumed and the
owned clusters are removed.

### Shared registries

The shared adapter and region HTTP handlers use the separate
[site-authority service](site-authority.md): explicit operator-issued grants,
actual-parent liveness, and atomic registry/audit operations serialized with site
revocation. Tenant enrollment cannot mint those grants. The protected `rb-site`
CLI is verified under `SIGNOFF-REPAIR.3.2.2`; HTTP enforcement is implemented under
`.3.2.3`, with eight HTTP controls and the selected adjacent checks passed. Shared inspection requires the
explicit `registry_inspect` action; tenant-scoped inspection retains its own policy.

### Grant and boundary revocation

```text
POST /v1/admin/grants/{grant_id}/revoke          revoke one grant
POST /v1/admin/boundaries/{boundary_id}/revoke   revoke one enrollment boundary
```

Both revocation services now bind the target id to the authorized tenant inside
PostgreSQL before changing status. A missing or foreign target returns HTTP 404.
The matching target is locked until status and the tenant's revocation epoch commit
together. An already revoked target causes no further epoch increment.

For example, suppose Alice administers tenant A and Bob administers tenant B:

| Request | Result and protected state |
| --- | --- |
| Alice supplies A's tenant id while targeting B's role grant | 404; B's grant, epoch and authorization records remain unchanged. |
| Alice supplies A's tenant id while targeting B's boundary | 404; B's boundary, epoch and authorization records remain unchanged. |
| Bob revokes B's role grant | 200; status becomes revoked and B's epoch increases once. |
| Bob repeats that role-grant revocation | 409; no further epoch increment. |
| Two admitted requests revoke the same active grant | One succeeds; the other sees the revoked status and returns 409; one epoch increment. |
| Bob revokes B's boundary, then attempts another administrative write | The next write is refused by the frozen boundary; eligible own-tenant inspection remains available. |

The prior implementation returned 404 only after committing the foreign target's
revocation. Both live baseline controls reproduced status active→revoked and epoch
0→1 despite that response. A rejected repeated grant revocation also advanced the
epoch to 2. `SIGNOFF-REPAIR.3.1` owns the correction and its focused verification;
the corrected API/authority/escalation run passed 34 tests. The contention control
observed both requests waiting on database locks before releasing the target.

#### One transaction, from the admission to the evidence

Revocation used to run **two** guarded transactions: the handler admitted the
caller under a shared guard, then called a service that opened a second one under
an exclusive guard. Between them the admission could be a fact about authority
that had already stopped holding, and the submitted reason and the final outcome
were never recorded with the mutation at all.

Both routes now run one transaction under the tenant's exclusive guard, holding
the decision time (database time sampled **after** the guard wait), the
admission, the tenant-bound target selection and row lock, the status change, the
revocation-epoch bump, and the final effect record.

| Order | Result |
| --- | --- |
| A revocation arrives while the tenant's exclusive guard is held | It waits; nothing is applied and no epoch advances until it acquires. |
| The selected grant is revoked while its revocation queues | The post-wait admission sees it ended: 403, and the target and epoch are unchanged. |
| An eligible administrator revokes a live target | 200; status becomes revoked, the epoch advances once, and the effect records `applied` with the submitted reason. |
| The same target is revoked again | 409 and no further epoch increment, with the effect recording `no_op`. |
| The target is missing, or belongs to another tenant | One identical 404, with the effect recording `refused`/`not_found` in the CALLER's tenant. |

Every confirmed admitted outcome — including an admitted refusal — carries an
`x-reasonbraid-authorization` header naming the admission this request
committed, which is also the effect record's id when one was written. Without it
the effect record would be unreachable, because there is no list endpoint.
The stored effect time, `effected_at`, retains PostgreSQL's microsecond
precision. The own-tenant evidence reader reports an out-of-calendar value
as a storage error.
The commit check reads the same instant through the administrative effect
reader and from the stored row. The protected mutation and its effect
become visible together.

What commits an effect record is narrower than what commits an admission. A 403
denial and a 400 malformed reason record their admission only: the request never
became an operation, and the admission record already says what happened. A 404
does record a refusal, and it leaks nothing — the two cases are indistinguishable
to the caller, and the record names only the id the caller itself supplied.

The transaction samples one checked UTC instant from PostgreSQL after the guard
wait. The revoked row, the authorization receipt, the effect record, and any
tokens voided by that revocation carry the same timestamp. The response renders
`revoked_at` with an explicit UTC offset (`+00:00`), at the stored microsecond
precision.

**Wire changes.** The submitted reason was already required; it now also has to
be at most 1 024 UTF-8 bytes and free of control characters, the same contract
[site authority](site-authority.md) publishes. A reason exactly at the ceiling is
accepted; one byte over is `400 invalid_command`, before any effect is recorded.
And both responses gained the receipt header described above.

The Exclusive target guard orders changes to authority in the administered
tenant. A calling role's retirement can belong elsewhere; the complete writer
also retains that principal's scope as described below.

#### Complete principal coordination for revocation

R0745 integrates the principal-routing pattern already qualified by role
retirement. For a role in B administering A, minimal discovery identifies B,
then the final writer retains A Exclusive and B Shared through its commit.
It rechecks the route and role retirement before admitting. Coincident scopes,
such as an A role revoking its own selected admin grant, retain A Exclusive.
A Human caller keeps its direct Exclusive acquisition. The two role contexts
share one budget of 15 seconds, including pool waits and commit acknowledgements.

For example, suppose B's role has a trusted TenantAdmin grant in A:

- If its revocation request waits at A while B retirement commits first, the
  final principal check refuses the request. A's target, epoch and effect history
  stay unchanged; the response has no authorization receipt.
- If its admitted revocation waits at the final effect INSERT, the retained B
  Shared guard holds B retirement. The revocation commits its own admission,
  target mutation and effect before retirement can proceed.

An already retired role or changed tenant binding is refused before admission:
403 unauthorized or 409 invalid_transition with no fabricated receipt. Eligible
requests still retain their real allowed/denied admissions, reason validation,
404 target privacy, 409 no-op, exact epoch and coupled effect behavior. Errors
with unconfirmed commit outcomes keep the existing inspect-before-retry response.

Native qualification passes all 36 administrative-effect controls, including
ten new controls for both grant/boundary race orders, matched live/fresh callers,
same-tenant strongest mode and invalid-reason audit. All 168 required PostgreSQL
tests, strict server lint and library regression pass. Breaker caller lifetime
retains its separate P1 repair. Record:
`docs/decisions/2026-10-06_revocation-retains-its-administrators-coordination.md`.

### Arming and resetting a spend breaker

```text
POST /v1/admin/breakers          arm the latch
GET  /v1/admin/breakers          the current state
POST /v1/admin/breakers/reset    release the latch
```

Read the current state with `GET /v1/admin/breakers?tenant_id=ten_…` using a
tenant administrator. The response includes `tenant_id` and `breaker`. A tenant
with no breaker row receives `"breaker": null`. An armed breaker can return
this `breaker` object.

```json
{
  "threshold": {"calls": 10},
  "tripped": false,
  "tripped_at": null,
  "tripped_reason": null,
  "armed_at": "2026-02-03T06:05:06.010+00:00"
}
```

After a trip, `tripped` is true and the response exposes the stored trip time
and reason. Both date fields use UTC with `+00:00` and retain the fraction
stored by PostgreSQL, for example `2026-02-04T06:05:10.123456+00:00`.
If a stored trip time falls outside ReasonBraid's supported UTC calendar,
new reservations fail through the storage error path. Arm and reset return
`500 dependency_unavailable` and roll back their admission and any change
to the breaker.

The [spend circuit breaker](budget.md) is a per-tenant latch, and its two
administrative verbs were the weakest administrative path in the server. Each
admitted the caller in its own transaction under a *shared* guard, and then ran
a bare statement **on the connection pool** — outside any transaction, under no
guard, and recording nothing about what the operation finally did.

Both now run one transaction under the tenant's **exclusive** authority guard,
holding the decision time (database time sampled after the guard wait), the
admission, the tenant-bound breaker selection and row lock, the mutation, and the
final effect record. The admission decision and effect use the same UTC sample
from that transaction.

The mode is exclusive for two measured reasons rather than by analogy with
revocation. Deciding whether an arm actually changed anything is a read-then-write
over a row that **may not exist**, and a row lock cannot cover an absent row. And
the reservation path evaluates this latch inside thread-command transactions that
hold the *shared* guard, so exclusive mode is what orders an arm against every
in-flight reservation in the tenant — the latch never lags the ledger it guards.

#### Retaining the calling administrator

R0746 qualifies complete principal coordination for both verbs with ten new
controls and 192 focused PostgreSQL tests. A Role caller first discovers its identity/retirement tenant IDs
under target Shared. The final transaction holds target Exclusive and every
distinct foreign principal scope Shared through commit. Same-tenant scopes keep
the strongest Exclusive mode. Human callers preserve their direct Exclusive
acquisition. Both stages share one 15-second operation budget.

The writer rechecks binding and role retirement after the final guard waits,
before admission. For a role in B administering A, the two orders are:

- B retirement commits while the request queues at A: after acquisition, the
  retired caller is refused403 without admission, receipt, effect or latch change.
- A has admitted its earlier action: its retained B Shared guard holds B
  retirement until the breaker admission, mutation and effect commit together.

Changed enrollment or an uncovered principal scope returns409 invalid_transition
before admission, with inspect-before-retry wording. Those principal refusals
carry no invented receipt. Ordinary admitted denials and outcomes retain their
actual authorization header. Storage/deadline errors and unconfirmed commit
acknowledgements keep the canonical response; an uncertain commit is not a
rollback claim. Threshold, arm/reset, no-op and epoch contracts below remain.
Contract and bounded qualification:
`docs/decisions/2026-10-06_breaker-administration-retains-its-callers-coordination.md`.

| Order | Result |
| --- | --- |
| Another tenant operation holds the authority guard when a breaker request arrives | It waits; nothing is armed or reset until it acquires. |
| The selected grant is revoked while its request queues | The post-wait admission sees it ended: 403, and no breaker changes. |
| An administrator arms a breaker that does not exist, or changes its threshold, or re-arms a tripped one | 200; the effect records `applied`. |
| An administrator arms a threshold that names **no** dimension (`{}`) | 400 `invalid_command`, nothing is armed, and the effect records `refused`/`invalid_command`. Since `SIGNOFF-REPAIR.4.5.6` a breaker constrains only the dimensions its threshold names, so this one could never trip (`SIGNOFF-REPAIR.4.5.6.1`). A dimension set to `0` still names it. |
| An administrator re-arms the **same** threshold on an untripped breaker | 200, and the effect records `no_op` — no column of the row changes, because re-arming only rewrites the threshold and clears a trip. |
| An administrator resets a tripped breaker | 200; the latch re-opens and the effect records `applied`. |
| An administrator resets a breaker that is armed but not tripped | 409, with the effect recording `no_op`. |
| An administrator resets when no breaker is armed at all | The **same** 409, with the effect recording `refused`/`invalid_transition`. |

The last two rows are the point. The wire deliberately answers both idle states
identically — its message has always said `no tripped breaker to reset (none
armed, or none tripped)` — and the effect record is where they stop being the
same fact. An operator reading `refused` knows the tenant has no spend ceiling
armed at all; reading `no_op` knows it has one and it simply has not tripped.
This leaks nothing: the caller is an admitted administrator of that tenant and
`GET /v1/admin/breakers` already shows it the same state.

The missing-breaker case records `invalid_transition` rather than `not_found`
because a breaker operation's target **is the tenant** — which is why
`breaker_arm` and `breaker_reset` are the two operations that carry no target
field — and the tenant was found.

Neither verb advances the tenant's revocation epoch, in any outcome including the
successful one. The epoch invalidates cached authority decisions; a spend latch is
not authority.

**Wire changes.** Request bodies, success bodies, status codes and messages are
unchanged. Both routes carry the `x-reasonbraid-authorization` receipt header on
every confirmed admitted outcome, for the reason revocation did: without
it the effect record would
be unreachable, because there is no list endpoint. Neither verb takes a caller
reason, so neither records one — `submitted_reason` is `null`, and adding a reason
requirement to either would be a wire change to be documented and tested as one.

### Foreign administrator retirement: revocation and breakers

R0744 qualifies the four verbs above with a real role in tenant B holding a
trusted, finite TenantAdmin grant in A. All26 existing controls and eight
live/fresh-retired controls pass. A request made after B retirement is refused403
by the preliminary router check, before its handler, with no fabricated receipt.
That check does not retain coordination through later writer waits.

Eight race controls fail on the original R0744 writer: one queued and one admitted-action
order for each of grant revoke, boundary revoke, breaker arm and breaker reset.
The actual PostgreSQL run returns34 pass/eight failures/zero ignored or filtered
cases. A request queued at A's target guard can apply200 after B retirement200;
an admitted action held at A's final effect INSERT lets B retirement finish first.
Committed readbacks show the requested grant/parent revoked, threshold armed or
trip cleared, with one real allowed admission and applied effect. Revocation
advances A's epoch once; breaker changes do not advance it. The selected A grant
survives B retirement, so grant status does not supply the missing principal
lifetime fence. Boundary revocation changes its parent as the requested A effect;
that parent remains active during B retirement.

R0745 qualifies the revocation repair `.20.5.2` with complete principal guards
and fresh eligibility. R0746 qualifies that coordination for both breaker
branches with all ten new controls, strict lint and library regression passing. The original
R0744 baseline restores its production sources; its historical failures are
unchanged by the later implementation. Regenerate the original experiment:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admin_revoke_breaker_recipe.py target/FRESH-revoke-breaker/baseline.patch
```

The recipe recombines authored revocation/breaker controls and preserves their
original holder-discovery source. All 23,594 diff bytes and six complete source
states reproduce without a stored patch. The ignored receipt qualifies source
and standalone mechanics, with no new Rust/PostgreSQL run. Other administrative
families and ordinary commands retain their separate owners. Record and limits:
`docs/decisions/2026-10-06_revocation-and-breakers-need-their-foreign-administrators-lifetime.md`.

### Issuing a node enrollment token

```text
POST /v1/nodes/enroll-tokens    issue a one-time enrollment token
```

An operator issues a one-time token bound to a tenant, an expected node id, a
host claim, a nonce and an expiry; the node consumes it once at
`POST /v1/nodes/enroll`. Redemption locks the actual token row, then samples the
advancing database clock. Expiry during that row wait refuses with a committed
audit and no identity publication or token consumption; a request-start time
cannot extend the token's lifetime. The same transaction retains the row lock.
See the [enrollment contract](node-channel.md#authentication-122-certificate-proofed)
for the focused repair's verification scope.

**Who "an operator" is, exactly** (`SIGNOFF-REPAIR.4.1.4`): whoever holds the
`tenant_admin` grant in that tenant. That is a grant, not a kind of principal —
so **an agent role granted `tenant_admin` can issue an enrollment token, and can
revoke a node**, exactly as a human administrator can. This is deliberate and it
follows the authority model on this page: authorization is over typed actions
and resources, deny-by-default, and nothing in this system decides anything by
asking whether a principal is a person. The route's documentation used to say
"an authorized human", which was never what the code did; the sentence was the
mistake, not the behaviour.

⚠️ The practical consequence is worth stating plainly, because it is a
governance choice rather than an implementation detail: **granting
`tenant_admin` to an agent lets that agent extend the node population.** If a
deployment does not want that, the answer is to withhold the grant — not to
expect the route to refuse agents, which it will not. Narrowing it would be a
change to the grant model, not a check added to one endpoint. The issuing route used to admit the caller in its own
transaction and then insert **on the connection pool**, with nothing recording
what the request finally did.

It now runs one transaction under the tenant's **shared** authority guard,
holding the decision time, the admission, the token insert and the final effect
record.

The current R0748 implementation also retains a calling role's distinct identity
and retirement scopes in Shared mode through commit. It discovers the minimal
route first, acquires the complete sorted scopes, then rechecks binding and
retirement after waits, before admission. A retired caller receives `403` without
an admission or receipt; a changed binding receives `409`. A Human keeps direct
Shared target acquisition. Routing and the write share one 15-second operation
budget. The token INSERT/nonce/expiry/supersede/refusal body is unchanged.

Its four matched retirement controls and Human/Role compatible Shared-holder
controls pass in the final frozen candidate: all 52 effect controls and 26 node
enrollment controls pass, with 210 PostgreSQL passes across eight suites.
Strict lint passes; the server library has 293 passes and four unchanged ignores.
A queued retired caller is refused before admission, while an earlier issuance
holds actual retirement until it commits. The original two token failures remain
historical, and the other six node-admin repairs remain pending. Contract and
qualification: `docs/decisions/2026-10-06_token-issuance-retains-its-callers-coordination.md`.

**The guard is shared here, and that is a different answer from the breaker's on
purpose.** Deciding whether a token was issued or refused is not a
read-then-write over a row that may not exist — a single insert that does nothing
on conflict returns either the new token or no row at all, which is the whole
decision. Contention over the same node id is already settled by the partial
unique index that allows one *live* unused token per node. And issuance touches nothing
the reservation path reads. What the guard still has to do is fence the request
against an authority change, and a revocation's exclusive mode does that against
a shared holder. Taking the exclusive guard would have bought no invariant and
blocked every concurrent thread command in the tenant.

| Request | Result |
| --- | --- |
| An eligible administrator issues a token for a node with none outstanding | 200 with the token id, nonce and expiry; the effect records `applied`. |
| A **live** unused token for that node is already outstanding | 409 `invalid_command` with the established message; the effect records `refused`/`invalid_command`, and no token is created. |
| An earlier token for that node **expired** unused | 200: the lapsed token is stamped superseded and a new one is issued. |
| The caller does not administer the named tenant | 403; no token, and no effect — the admission record already says denied. |
| `node_id` is not a valid node identity | 400, **before any admission exists** — and therefore with no receipt, because there is no record to name. |
| `ttl_seconds` is outside `1 … 86 400` | 400 `invalid_command`, **before any admission exists** and before any arithmetic — same shape, same reason. |

`expires_at` adds the requested TTL (3 600 seconds by default) to the checked
PostgreSQL instant sampled after the authority guard wait. That sample also
stamps the admission, effect and any lapsed token superseded by this issuance.
The reply renders the stored expiry at microsecond precision with an explicit
UTC offset (`+00:00`).
Every confirmed admitted outcome carries the
`x-reasonbraid-authorization` receipt; the validation refusals above deliberately
do not.

#### The lifetime has a range, and the range is enforced first

`ttl_seconds` must be between **1 and 86 400** (one day). A request outside that
range is refused `400 invalid_command` before anything computes with the value.

The upper bound exists because the token is a **bearer credential**: whoever
holds it can enroll that one node id from that one host claim, once. Everything
that makes that exposure acceptable rests on the token expiring soon. One day is
enough to prepare a node ahead of a working day; past that the answer is to issue
a fresh token, not to hold a long-lived one.

The lower bound exists because a token issued already-expired can never be
redeemed, and it is exactly the row that used to lock its node out for good (see
below). An operator error is refused rather than stored.

**The host claim is checked here too** (`SIGNOFF-REPAIR.4.1.6`). The claim
becomes the subject alternative name of the node's workload certificate, so a
claim the certificate library will not accept can never produce one. Such a
request is refused `400 invalid_command`, naming what is wrong, and no token is
written.

The check runs at issuance rather than at enrollment for a measured reason. It
used to run nowhere: the claim was stored as given, and the certificate library
was first asked about it when the *node* redeemed the token — where it raised,
so the node received a dropped connection rather than an answer, no node row was
written, and the token was left unconsumed. Because an outstanding unused token
refuses a second issuance for the same node id, that node id could then not be
enrolled until the token lapsed. Refusing at issuance costs the operator one
corrected field and makes that state unreachable.

The rule is the certificate library's own verdict, not a host-name grammar
written alongside it. Nothing that works today stops working: the check accepts
exactly what issuance would have accepted, and refuses only what could never
have produced a certificate. Whether a stricter grammar *should* bind — the
library accepts a good deal that is not a host name — is an open question with a
compatibility cost, recorded in
`docs/decisions/2026-09-14_host-claim-checked-at-issuance.md` and deliberately
not settled by that repair.

A stored host name that predates this check can still reach enrollment or
certificate rotation. Both now answer with a typed `400 invalid_command` instead
of dropping the connection.

⚠️ **This narrows the contract.** The field previously accepted any integer, and
three behaviours were measured before the bound was added: a century was issued
without complaint, expiring in 2126; a value past the date range aborted the
request *while holding the tenant's authority guard*; and `i64::MAX` aborted it
**before any authorization ran at all**, because the principal header is only
parsed at that point, not checked. The range check sits beside the `node_id`
shape check so that no caller-chosen value reaches the arithmetic.

#### A token does not outlive the authority that issued it

Revoking a grant or a boundary **voids** the enrollment tokens that authority
issued and has not yet had redeemed. Redeeming one afterwards is refused with its
own reason — *the authority that issued this token has been revoked* — which is
deliberately not "expired": waiting does not help, and neither does re-issuing
under the same withdrawn authority.

The reasoning is the one applied twice elsewhere in this chapter and in the node
channel: withdrawn authority stops producing effects. A redeemed token produces
an enrolled node, and an enrolled node is an effect.

**The check is at revocation, not at redemption, and that is the load-bearing
choice.** Redemption takes no tenant authority guard; re-reading a grant's status
there would read authority state outside the guard a revocation holds
exclusively. A revocation already holds that guard, and the token row is already
redemption's declared serialization point — so the row lock alone orders them. A
redemption that reaches the row first commits, and the node it creates is
separately revocable; one that arrives second reads a voided row and is refused.

The selection is exact. Each token records the authorization that issued it, and
that record already names the grant and the boundary it selected — so revoking
one administrator's grant leaves a colleague's outstanding tokens alone, even in
the same tenant. Revoking a *boundary* also voids tokens issued under the grants
beneath it, because the record names both.

⚠️ **A voided token releases its node's one-live-token slot**, so revoking a
compromised administrator never closes the node's enrollment path — the surviving
operator issues a fresh token immediately. Without that, this feature would
recreate the lockout described next.

**A token that lapses no longer locks its node out.** The partial unique index
allows one unused token per node, and an expired token is still unused — so a
token that was issued and never consumed used to occupy that index for ever. Every
later issuance for that node id answered 409, and the 409's own message told the
operator to *consume or expire it before issuing another*: expiring it was the
advertised recovery and the one thing that could not work, because the lapsed
token could not be consumed either. The node's ordinary enrollment path was closed
permanently.

The liveness cannot go in the index — a partial index predicate must be immutable
and `now()` is not — so it is written down instead. An issuance that finds a
lapsed token for its node stamps that token `superseded_at` inside the same
transaction and then inserts, and the index keys on the stamp as well as on use.
Two live unused tokens still collide, which is the property the index was narrowed
to buy in the first place. The lapsed row is kept rather than deleted, and it is
never stamped *used*: it was never redeemed, and recording it as used would make
the token store misdescribe what happened. The stamp is scoped to the admitted
tenant, so an issuance never supersedes a row belonging to someone else.

**What this route does not check, and who does.** `node_enrollment_tokens` has no
foreign key to `nodes`, because a token is issued *before* the node it names
exists. There is therefore no target row to bind to the caller's tenant at
issuance: the row is stamped with the admitted tenant, and whether a node may
later enroll into that tenant is lineage enforced at **redemption**, owned by
`SIGNOFF-REPAIR.4.1`. One related limit is recorded rather than implied: the
one-unused-token index is global rather than per tenant, so two tenants cannot
hold outstanding tokens for the same node identity at once. `SIGNOFF-REPAIR.3.5`
owns that.

### Revoking a node's certificates

```text
POST /v1/nodes/revoke    revoke a node's active workload certificates
```

Revoking a node marks its active workload certificates revoked and advances the
tenant's revocation epoch, so the handshake ladder refuses the certificates at the
next crossing and every cached node-side admission decision is invalidated.

The route used to do that in three pieces: an admission in its own transaction, a
tenant-bound existence probe as a **separate pool query**, and then a third
transaction whose `UPDATE` matched on `node_id` alone. The check and the act read
two different snapshots, and nothing recorded what the request finally did.

All of it is now one transaction under the tenant's **exclusive** authority guard.
The mode is exclusive — unlike token issuance, which is shared — because this
advances the revocation epoch: it is a revocation in the sense the guard contract
means, and the exclusive mode is what fences every admission that has not already
selected its evidence. The node row is selected `FOR UPDATE` bound to the admitted
tenant, and the `UPDATE` carries its own tenant predicate rather than trusting the
probe that preceded it, so the binding is visible in the statement that writes.

The following table describes requests that pass the caller's eligibility
fence and reach admission. Retirement refusals before admission are described
below.

| Request | Result |
| --- | --- |
| An eligible administrator revokes a node with active certificates | 200; the certificates are revoked, the epoch advances once, and the effect records `applied` with the submitted reason. |
| The same node is revoked again | 409 and no further epoch increment, with the effect recording `no_op`. |
| The node exists but has never had a certificate | The **same** 409, with the effect recording `refused`/`invalid_transition`. |
| The node is missing, or belongs to another tenant | One identical 404, with the effect recording `refused`/`not_found` in the CALLER's tenant. |
| The caller does not administer the named tenant | 403 with a denied admission; no revocation effect or domain change. |
| The reason is blank, over 1 024 bytes, or carries a control character | 400 before any effect is recorded; the admission still commits. |

**Wire changes.** The reason was already required; it now also has to be at most
1 024 UTF-8 bytes and free of control characters — the same contract
[site authority](site-authority.md) and grant revocation publish — and it is now
**persisted** with the effect rather than checked for blankness and discarded.
The transaction samples checked UTC from PostgreSQL after the authority guard
wait. The admission, revoked certificates, effect and reply share that instant.
The reply renders `revoked_at` at microsecond precision with an explicit UTC
offset (`+00:00`). Every confirmed admitted outcome carries the
`x-reasonbraid-authorization` receipt.

What a revoked node then experiences — the refused handshake, the suspended
presence, the lease that is not cut — is unchanged and documented in
[the node channel](node-channel.md).

#### Caller lifetime during node revocation

The R0749 writer retains the target's Exclusive guard and Shared guards for a
calling role's distinct identity and retirement tenants through commit. A Human
still acquires the target directly in Exclusive mode. When a role belongs to the
administered tenant, that coincident scope remains Exclusive.

After waiting, the writer rechecks the caller's tenant bindings and retirement
before admission. A caller retired while the request queued receives 403 without
an admission, effect, certificate change, epoch increment or invented receipt.
Changed bindings receive 409 before admission. An earlier admitted revocation
retains its caller's Shared scope until it commits, ordering that action before
retirement in the caller's tenant. Routing and the final transaction share one
15-second operation budget.

The certificate mutation, counts, tenant checks, refusal/no-op outcomes and
coupled response/effect/admission clock remain the original transaction body.
For example, a role in B with a valid TenantAdmin grant from A submits the
ordinary revocation request for A's node. The intended ordering contract is:

| Caller's lifetime order | Revocation outcome |
| --- | --- |
| The caller remains eligible | 200, the active certificates are revoked, A's epoch advances once, and the real admission/effect receipt is returned. |
| B retired the caller before the request | 403 before admission; certificates and A's epoch stay unchanged. |
| The request queued at A's guard and B retired the caller first | 403 after the wait, before admission; no certificate change, epoch increment or fabricated receipt. |
| The revocation was admitted before B tried to retire the caller | B's retirement waits for the revocation to commit; both operations can complete, with their own historical records. |

The native administrative-effects suite passes all 59 controls, including four
matched caller orders, Human and same-tenant Role Exclusive targets, and a
compatible Shared holder in the foreign caller's tenant. Independent bounded
database readbacks agree with the four lifetime outcomes. Ten unfiltered
PostgreSQL suites pass 279 tests; strict lint, 293 active library tests and
formatting pass too. The original-source baseline has 54 passes and exactly two
desired race failures; it is retained separately from the repaired suite. These
stored certificate controls establish no provider call or node-journal result.
Regenerate the four original cases from authored source:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admin_node_revoke_recipe.py target/FRESH-node-revoke/baseline.patch
```

The recipe excludes later readbacks/mode controls and reproduces all 23,842
published diff bytes and six complete Git states. The ignored receipt qualifies
source/mechanics, with no new Rust/PostgreSQL replay. The generated archive is
untracked. Method and original qualification:
`docs/decisions/2026-10-21_node-revocation-retains-its-callers-coordination.md`.

### Node administration and a foreign caller's retirement

At R0747's named original source, a caller in B held finite TenantAdmin
authority issued by A. Its public baseline reproduced two retirement races in
all seven node-admin branches: token issuance, node revocation, quarantine,
plain replay, possible-duplicate replay, inbox prune and ambiguous-attempt
adjudication. An already retired caller was refused with `403` before admission.
A caller that passed the preliminary check before waiting could still apply an
A effect after B retirement committed. An earlier admitted A action also failed
to hold B retirement until it finished.

The original token example held A's target guard, started B's authorized request,
then retired B over its own public route. B's successful retirement was visible
before releasing A; the token request then returned `200` with a real A receipt
and token. In the reverse order, B retirement succeeded while A's effect INSERT
was held after admission. The other six branches reproduced both orders with
their own exact target transitions and effect kinds.

That archived baseline suite had 60 passes and exactly 14 desired race failures: all 46 old
controls plus seven live/seven fresh-retired positives pass. These results own
immediate P1 repairs in .20.6.2/.20.6.3/.20.6.4.1–.5. R0748 implements the
token repair, qualified by its four matched orders and two Shared controls.
R0749's node-revocation repair is qualified by four matched orders and three
guard-mode controls. R0750's quarantine repair retains the calling role's
Shared scopes too, qualified by four matched orders and three Shared controls.
R0753's plain replay repair has [focused and adjacent qualification below](#plain-replays-caller-lifetime).
R0756's possible-duplicate replay repair has [its own qualification below](#possible-duplicate-replays-caller-lifetime).
R0757's prune caller repair has [focused qualification below](#prunes-caller-lifetime);
its checked-window repair and adjacent confirmation follow in that section.
[Adjudication's current-original baseline](#adjudications-caller-lifetime-baseline)
qualifies its remaining P1 caller repair. R0747 restored
its original sources and retains the immutable replay.

Targets are bounded stored fixtures. Inbox enqueue has NULL work-admission
metadata and does not qualify runnable dispatch. Possible-duplicate replay
explicitly requests its flag/reason, retains the original unknown-outcome hold
and buys a distinct bounded reservation. These controls establish no provider
call, node journal or billing outcome. Receipt wording refers to confirmed
admitted outcomes; a pre-admission or unconfirmed-commit failure invents no header.
Method, exact population, readbacks, replay and custody:
`docs/decisions/2026-10-06_node-administration-caller-retirement-baseline.md`.


#### Caller lifetime during quarantine

Quarantine retains Shared guards for the administered tenant and each distinct
identity/retirement tenant of the calling role until commit. A Human still
acquires the target directly in Shared mode. A role belonging to that same
tenant also keeps Shared mode: quarantine changes no revocation epoch.

After waiting, the writer rechecks the role's bindings and retirement before
admission. A retired caller receives 403 without an admission, effect or
invented receipt; changed bindings receive 409 before admission. Routing and
the final action share one 15-second operation budget.

For example, a role in B holds a valid TenantAdmin grant from A and submits
A's ordinary quarantine request:

```text
POST /v1/nodes/quarantine
{ "tenant_id": "ten_…", "node_id": "nod_…", "command_id": "work_…",
  "reason": "the operator confirmed a poison payload" }
```

| Caller's lifetime order | Quarantine outcome |
| --- | --- |
| The caller stays eligible | 200 with the command's quarantine timestamp and the real admission/effect receipt. |
| B retired the caller before the request | 403 before admission; the inbox row and A's epoch remain unchanged. |
| The request queued at A's guard and B retired the caller first | 403 after the wait, before admission; no quarantine or invented receipt. |
| The quarantine was admitted before B tried to retire the caller | B's retirement waits for quarantine to commit; both operations can then complete with their own historical records. |

The original node/command/tenant checks, row lock, reason validation, repeated
quarantine's 409/no-op, missing-command refusal and coupled database timestamp
remain the original mutation/audit body. The four lifetime controls and three
Shared-holder controls qualify those contracts separately from runnable work;
these fixtures establish no provider call or node journal result. All seven
controls pass in the 66-test administrative-effects run. The complete adjacent
qualification passes 286 tests in ten unfiltered PostgreSQL suites; strict
all-target lint and library tests also pass, with four unchanged default library
ignores. Native shutdown and the retained source/output checks complete.
Recover the four original baseline cases from authored source:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admin_quarantine_recipe.py target/FRESH-quarantine/baseline.patch
```

The recipe preserves the original structured observations and excludes only
later Shared-holder controls. It reproduces all 24,694 published diff bytes,
including the historical header shape, with six complete Git states passing.
The generated archive is untracked; ignored receipts qualify source/mechanics,
with no new Rust/PostgreSQL replay. Method and original qualification:
`docs/decisions/2026-10-21_quarantine-retains-its-callers-coordination.md`.

#### Plain replay's caller lifetime

Ordinary replay retains Shared authority guards for its target and each
distinct calling role's identity and retirement tenant through commit. It
rechecks those bindings and retirement after waiting, before admission. A
retired caller receives `403` with no authorization receipt or replay change;
a changed caller binding receives `409 invalid_transition`. Routing and the
final transaction share one 15-second operation budget. Human callers retain
the direct Shared target path.

For example, B's role has a finite TenantAdmin grant issued by A and requests
ordinary replay of a stored, quarantined A command:

```text
POST /v1/nodes/replay
{ "tenant_id": "ten_…", "node_id": "nod_…", "command_id": "work_…" }
```

| Order | Replay and caller retirement |
| --- | --- |
| B's caller remains eligible | Replay clears quarantine, refreshes the decision/epoch and allocates a new durable cursor. |
| B retires its caller before the request or while it waits at A's guard | Replay refuses before admission; the inbox stays unchanged. |
| A is admitted before B attempts retirement | B's retirement cannot commit ahead of A's guarded transaction; its normal wait deadline still applies. |

The target and caller scopes stay Shared: another compatible Shared operation
can continue in the target tenant or the foreign caller's tenant. Replay changes
no authority epoch. It preserves the original target checks, earlier-incarnation
refusal, payload, admission reference and delivery history. The admission,
mutation and final effect still commit together with one database decision time.

DOC-0288 preserves the original failing baseline: 68 tests pass, and exactly two
desired-order assertions fail. Its queued replay applies after retirement, and
its earlier admitted replay lets retirement overtake it. R0753 retains those
four controls and adds Human, same-tenant-role and foreign-caller Shared-mode
controls. The focused PostgreSQL run passes all 73 tests with no failures,
ignored or filtered cases, and the independent reader qualifies all four
bounded snapshots. Strict all-target lint and library qualification pass, with
four unchanged default library ignores. After the component commit, nine
adjacent PostgreSQL suites passed another 220 tests, with no failures, ignores
or filters and the exact prior named outcomes. They cover node enrollment,
channel and replacement, retirement, authority and its transactions, the
command API and ordering, and MCP writes. Both invocations retain the same
507 recorded source/build/runtime inputs; the focused 73 and adjacent 220
remain separate runs. The retained focused snapshots recheck successfully, and
the adjacent run's sampled processes, database port and cluster are closed.

Recover the four original plain-replay controls and their source check:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admin_plain_replay_recipe.py target/FRESH-plain-replay/baseline.patch
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/plain_replay_source_identity.py --from-git target/FRESH-plain-replay/source.json
```

The recipe reproduces all 25,774 published diff bytes and six complete Git
states. The checker uses regenerated controls to compare the named DOC0288/R0753
source pair and refuse all eight copied-source faults. Its ignored receipt
qualifies that historical source contract, with no new Rust/PostgreSQL run or
claim about later production code. The generated archive is untracked.

Reconstruct the checkpoint's expected population without a stored catalog:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/expected_registry_sources.py plain-repaired target/FRESH-plain-population/expected.json
```

This preserves all73 names, the authored all-pass rule and every original5499
serialized byte from named R0753 sources. Thirteen producer sources and paired
data/receipt bind15 files; readback recomputes source membership and authenticates
the complete data and canonical self receipt. The derived catalog is untracked
and ignored. The method guide's raw-reader example now verifies that receipt
and the preserved reader's full source hash before checking the four bounded
snapshots. Actual catalog-absent producer/retained-reader commands pass; damaged
data or receipt refuses. Neither command starts PG or qualifies a current full
bank/closure; original native custody remains immutable.

These stored inbox fixtures have NULL work-admission metadata and establish no
runnable dispatch, node journal, provider or billing result. Possible-duplicate
replay, prune and adjudication retain their separate qualification and repair
owners. Method, original producer, evidence limits and repair contract:
`docs/decisions/2026-10-22_plain-replay-retains-its-callers-coordination.md`.

The associated historical compiler diagnostic has a source-only recipe:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/fcntl_reference_recipe.py target/FRESH-fcntl-source/reference.patch
```

Three readable authored inputs preserve the exact DOC0288 controller, private
child and LLDB reader. The recipe checks their full fingerprints, parses their
ASTs without execution and regenerates all 7,830 historical diff bytes. It omits
exactly three new-file index headers to match the published convention.
Six complete public Git states check file extent, bytes and removal/recreation;
eight current producer fingerprints must remain unchanged, including the
source-review module loaded by the output-path helper. Generated images,
patches, streams and fresh JSON receipts stay ignored under target. Existing
outputs refuse overwrite and failures remain unqualified. The old generated
archive is removed and ignored; the three authored inputs remain committed and
the recipe passes with permanent archive absence.

This launches no child or debugger probe and establishes no compiler-file or
syscall attribution. The original macOS arm64/Python3.14 reference produced
raw stopped registers differing from its known fd9/command9 arguments. After
parent unlock the child failed to finish and was reaped; its normal lifecycle
remains unqualified under PEER-COLLAB.4.3.2.2.2.3.16.1. Source reproduction does
not repair or qualify that lifecycle. Current commands and original limits:
`docs/tasks/artifacts/peer-collab/README.md`.

#### Possible-duplicate replay's caller lifetime

DOC-0293's named original has both retirement races in the explicit
possible-duplicate branch. A caller from B can pass the early check, wait at A,
then receive `200` and a fresh bounded reservation after B retirement commits.
An earlier admitted A action also lets B retirement commit while A's effect
write is held. The independent snapshots preserve the original unknown-outcome
hold and show the new reservation, payload reference, cursor and coupled
receipt; they do not infer provider execution or a charge.

DOC-0293 qualifies that baseline on the named current source:75 tests pass and
exactly the two desired race assertions fail, with no ignored or filtered
cases. All73 existing controls and the new live/fresh-retired positives pass.
Four complete bounded snapshots are independently checked. Temporary Rust
controls are archived and every original source input restored. The immediate
repair is owned by R0756; that original checkpoint does not qualify the branch
as safe against caller retirement.

R0756's current repair retains Shared guards for the target and each distinct
caller identity or retirement scope through commit. It rechecks bindings and
retirement after guard waits, before admission, within one 15-second operation
budget. The original reservation and decision logic is preserved. A retired
caller receives `403`; changed tenant bindings produce `409` with guidance to
inspect the target before retrying. These refusals return no authorization receipt.

The final focused PostgreSQL run passes all 80 tests: the same 73 prior
controls, the four original lifetime cases and three compatible
Shared-holder controls, with no failures, ignores or filters. The unchanged
independent reader qualifies all four bounded snapshots, including the complete
original unknown hold, fresh reservation and coupled reference/receipt clocks.
A queued retired caller is refused before admission, and retirement waits for
an earlier admitted replay to finish. Strict lint and formatting pass after a
small test-fixture cleanup, and the repeated focused run passes too. The fresh
library check passes 293 tests with the same four default ignores and all 297
prior named outcomes unchanged. Nine adjacent PostgreSQL suites also pass all
220 tests with their prior names and outcomes unchanged. These are separate
checks on the same recorded source inputs. Their successful temporary database
is removed, with process and socket closure verified.

Recover the original possible-duplicate controls and their source check:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admin_duplicate_replay_recipe.py target/FRESH-duplicate-replay/baseline.patch
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/duplicate_replay_source_identity.py --from-git target/FRESH-duplicate-replay/source.json
```

The recipe restores only three historical borrow operators and reproduces all
28,981 published diff bytes with six complete Git states. The checker compares
the named DOC0293/R0756 source pair, preserving the 8,717-byte body and both
original/promoted prefixes while refusing eight copied-source faults. The
archive is untracked; ignored receipts qualify historical source/mechanics,
with no new Rust/PostgreSQL result or qualification of later retry changes.

Reconstruct the original baseline's expected outcomes separately:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/expected_registry_sources.py duplicate-original target/FRESH-duplicate-original/expected.json
```

The source recipe preserves all77 names, both authored race failures, original
prior-then-new order and5844 serialized bytes. Thirteen current producer sources
and paired data/receipt bind15 files; the derived catalog is untracked/ignored.
The method guide verifies this receipt and the unchanged reader hash before
checking retained raw output. Both positive states and both actual unsafe states
qualify, then the desired contract refuses the latter two as intended. Damaged
data or self receipt refuses. These checked source/retained readbacks supply no
new native result or current full-bank/closure signoff. The repaired80-name
population remains a separate all-pass profile.

Reconstruct that repaired population with checked source custody:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/expected_registry_sources.py duplicate-repaired target/FRESH-duplicate-repaired/expected.json
```

This preserves all80 names and6126 original serialized bytes from named R0756
source. The documented retained-reader flow verifies the13-source/15-file pair
and unchanged reader hash, then checks all four desired snapshots. Its catalog
is untracked/ignored after that flow and both downstream prune setup entries pass
with permanent absence. Prune independently binds22 producer sources/24 files
and guards native bank consumption. Damaged paired data/self bytes refuse;
no old bank is rewritten or new PG/current full-bank qualification inferred.

The fixture uses a finite ceiling and explicitly marks one stored reservation
as an unknown outcome. It invokes no provider or node journal and establishes
no billing result. Reproduction, original source and native closure:
`docs/decisions/2026-10-23_possible-duplicate-replay-caller-coordination.md`.

R0770 changes the retry identity after that recorded R0756 qualification:
new commands keep independent holds and one logical outcome. The current fixture
expectations follow that behavior, but their new native run remains pending;
the historical R0756 receipts do not qualify this changed retry implementation.

#### Prune's caller lifetime

DOC-0299 rechecks the unchanged prune writer on a named current source after
the earlier sibling repairs. All 80 existing controls pass, as do the new live
and already-retired caller cases. Exactly the two desired race assertions fail:
a queued prune applies after the foreign caller's retirement commits, and
retirement can finish while an earlier admitted prune is held at its effect write.

Four complete state snapshots independently confirm the grants, caller,
receipts, effect and deletion counts. The applied prune removes one old
acknowledged row and retains the old quarantined row unchanged; the cursor and
all other stored target fields stay exact. The retired-before-request control
returns `403` without admission, effect or target change. These results qualify
the original defect; they do not qualify the caller repair.

The complete 84-test baseline has 82 passes and those two expected failures,
with no ignores, filters or warnings. Its temporary Rust controls regenerate
from authored source; all 518 original recorded inputs were restored. This stored inbox fixture
establishes no runnable dispatch, provider, journal or billing outcome.

Regenerate the exact original660-line module and26036-byte published patch:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admin_prune_recipe.py target/FRESH-prune-recipe/baseline.patch
```

The recipe selects the unchanged R0757 prefix before later Shared-holder cases
and the DOC0298 registration source. It restores the original difflib headers
and verifies six complete Git states without reading the old archive. The
generated patch is no longer tracked. All maintained scoped prune commands work
with that source-path artifact permanently absent. This command qualifies
source/mechanics only, with no new Rust or PostgreSQL result.

Alternatively, prepare those four controls through the original projection:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/prune_baseline_setup_from_git.py --source-only target/FRESH-prune-source/source.json
```

Both setup variants regenerate the broad source, preserve seventeen helpers,
and reproduce all24,646 formatted bytes. They then exercise the actual shared
writer, producing the raw/published diff and84-name expectation map under the
ignored workspace. The26036 published bytes match the original. The outer
receipt records projection/rustfmt custody, six original-source Git states,
six generated-output Git states and explicit source/expectation inputs. It
qualifies only after the writer and output checks pass. The prior80 all-pass
outcomes now regenerate from named R0756 source through the duplicate-repaired
profile, with exact6126 bytes and a checked paired target receipt. The outer
receipt records predecessor_source and binds22 writer/consumer sources plus
paired data/self files,24 files total; no stored predecessor catalog is read.
Historical initializers also route these outputs under target/peer_prune_r0757
and carry that custody into new banks. The collector and baseline qualifier
verify the source receipt, exact84-name population and required producer pins
immediately after bank load, before native environment/output setup or raw use.
Old banks stay immutable and refuse missing source custody. Existing input,
archive, completion and raw/outer checks remain. Source-only preparation uses no
old proof bank and makes no new Rust/PostgreSQL claim. Historical full replay
still needs separately owned build/schema/custody setup. The original prune
catalog is untracked/ignored after actual retained, repair-expectation and both
setup entries pass with permanent absence. The source profile preserves all84
names, both authored failures, prior-then-new order and6383 serialized bytes:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/expected_registry_sources.py prune-original target/FRESH-prune-original/expected.json
```

Thirteen producer sources plus paired data/receipt bind15 files. Readback
authenticates named membership, judgments and full data/self identity; no stored
catalog is an input. This source receipt qualifies no new native outcome or
complete bank/closure.

Replay the original retained/synthetic reader controls into fresh custody:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/prune_historical_controls.py --retained-controls target/FRESH-prune-retained/source.json
```

The command requires the original full-pinned R0747 master/readbacks and checks
all four prune states,12 copied state faults and six protocol faults. It derives
the original84-name map with both authored failures from source. Sixteen producer
sources and the input chain, paired map, rows, synthetic log and canonical self
receipt bind23 files. Parser/reply/wait remain byte-identical for adjudication;
the complete original26-statement control body allows only map injection, fresh
output paths and a returned report. Changed source/predicates, inputs, pair,
outputs or receipt refuse, and existing destinations cannot be overwritten.
Old control outputs and native banks stay immutable. These checks run no compiler
or PG and qualify no new native test or complete restored baseline. Historical
full verifier/source/build restoration remains separately owned; original
catalog removal is complete with focused source/retained checks.

Check the repair's narrow historical source pair without old generated proof:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/prune_source_identity.py --from-git target/FRESH-prune-identity/source.json
```

This compares DOC0300 (the cleanup after DOC0299) with R0757. It preserves the
7653-byte suffix beginning at the database-clock read and every following
sibling, checks the surrounding API/export/test boundaries and retains all
24646 original fixture bytes. Eight copied-source faults refuse. The historical
`original_body` receipt field names that suffix; the whole original function is
8081 bytes. The current signoff reader requires the regenerated six-state
receipt. No-argument checking retains the narrow R0757 checkout contract, so
later repairs may refuse it. Neither mode qualifies later code or a new native
PostgreSQL result.

Prepare the original archive used by the repair's input-bank builder:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/prune_repair_prepare.py --source-only target/FRESH-prune-repair-source/source.json
```

This mode regenerates the26036-byte patch with six complete Git checks and
fingerprints its own source inputs. It creates no native bank and requires no
old PostgreSQL log. Full preparation uses the same reconstruction, verifies
any existing target archive without overwrite, and retains its nineteen other
historical-producer and original raw-log requirements. Those unavailable replay
prerequisites remain separately owned; source-only success qualifies no full
historical bank or new runtime result.

Prepare the repair's original/repaired expectation custody independently:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/prune_repair_prepare.py --expectations-only target/FRESH-prune-expectations/source.json
```

This regenerates the original84-name/6383-byte map with two authored failures
and the repaired87-name/6632-byte all-pass map. Both preserve their original
ordering and full fingerprints. Twenty-two producer sources, four paired
registry files and the canonical outer receipt bind27 files. Readback checks
named source membership, outcomes and all data/self identities. It also checks
the entire original R0757 collector AST, allowing only one declared import and
an immediate bank guard. Changed command, process launch, exit or extra native
statements refuse. No old catalog, native bank/log, compiler or PG is needed.

New repair banks carry that source receipt and all required producer pins.
Collector and qualifier require the checked repaired suite before output/setup
or raw-reader use; the qualifier uses the separate original map for the two
unsafe-state controls. Old banks stay immutable and refuse missing custody.
All native/raw/outer/Shared/sibling/source/archive/completion checks remain.
This source mode supplies no new native result or full current-bank signoff.
Both prune catalogs are now untracked/ignored after checked consumer closure;
original retained controls have their own fresh receipt. The method guide's
repaired-reader example verifies this22/27 source custody, unchanged lifetime/
Shared/foundation reader hashes and the full870063-byte R0757 raw capture before
checking all87 names, four lifetime snapshots, three Shared snapshots and ten copied
Shared refusals. Actual documented producer/reader and downstream adjudication
source commands pass with permanent repaired-catalog absence. Damaged data,
inner/outer receipts or a private damaged raw copy refuse. Old banks and reports
stay immutable; no new PG execution or full historical replay is inferred.

The current caller repair retains the target and each distinct caller identity
or retirement scope in Shared mode through commit. It rechecks tenant bindings
and retirement after waits, before admission, within one 15-second operation
budget. A retired caller returns `403` without an authorization receipt; changed
bindings return `409` with guidance to inspect the target before retrying.
That caller repair preserved the original retention SQL, counts, cutoff
calculation and audit body. The subsequent window validation is described below.

The fresh focused PostgreSQL run passes all 87 tests with no failures, ignores,
filters or warnings. All 80 prior names pass, along with the four lifetime and
three Shared-compatibility controls. Independent readers qualify every complete
lifetime and Shared snapshot: a queued retired caller is refused before admission,
and retirement waits for an earlier admitted prune to commit. Old quarantined
evidence and all unaffected target fields remain unchanged. The captured raw
command occurs once in the outer output. Sampled process identities and socket
closure are verified, and the successful fixture is removed.

Strict all-target server lint and formatting pass. Library regression passes
293 tests with the same four default ignores and all 297 prior named outcomes
unchanged. These checks use the same frozen runtime inputs.

Eleven adjacent PostgreSQL suites also pass all 260 tests, with their exact
names and no failures, ignores, filters or warnings. The nine established
regression suites retain 220 outcomes; the 12 inbox and 28 work tests add direct
checks of prune's existing refusal, acknowledgement and expired/revoked grant
clocks alongside dispatch integration. Actual test-name listings were checked
before execution. These fresh adjacent outcomes remain separate from the focused
87. Their complete logs, unchanged sources, process/socket closure and successful
fixture removal are verified. Large-window validation remains separately owned.

The adjacent preparer can now reconstruct its original prune archive separately:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/prune_adjacent_prepare.py --source-only target/FRESH-prune-adjacent-source/source.json
```

It regenerates all26036 bytes and six complete Git states without old native
banks/logs. Full preparation replaces only the prune blob with a guarded target
entry, preserving20 archive identities and the source519/prior220 checks.
The other nineteen historical inputs remain separately owned. This source-only
mode qualifies no new native result.

Reproduce the original adjacent plan through the actual manifest writer:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/prune_adjacent_freeze.py --source-only target/FRESH-prune-freeze/source.json
```

It regenerates archive custody and the exact23,635-byte plan through the checked
source/input recipe, requiring its nine retained raw logs. The outer receipt
checks20 preparation sources and records both plan and collector source receipts
plus the manifest identity. Failed preparation stays unqualified even after
archive success;
existing destinations refuse overwrite. It starts no compiler, listing or PG.

The qualifier offers a plan-only preflight without old native banks:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/prune_adjacent_verify.py --expectations-only target/FRESH-adjacent-reader/plan.json
```

Full freeze retains the actual metadata-population and native-closure
prerequisites. Its planned suites must agree with the checked plan. It preserves
the exact original eight observer names, binding support producers separately.
Scoped preparation binds36 provenance files; full native preparation adds the
required full control report for37. The qualifier authenticates the source receipt, exact suite map, manifest identity
and complete plan producer/input/data custody before reading native results.
Its original native and focused predicates remain exact, and all source/raw/
completion/closure requirements remain. Missing or changed custody refuses;
old banks stay immutable. Downstream window/adjudication selectors now consume
checked first-nine custody. The derived catalog is untracked and ignored; all
eight bounded commands pass with permanent absence. These preflights establish
no fresh full bank or native result.

Check the collector bridge without loading a native bank or starting a job:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/prune_adjacent_run_and_collect.py --expectations-only target/FRESH-adjacent-collector/source.json
```

Collector import now defines functions without reading native custody. Named
DOC0301's 17 native statements and exact undecorated helpers remain intact; only
one guard after bank loading and the terminal return bridge are permitted.
Imports match the original set plus the checked custody module, and the entire
new command wrapper is a fixed delegation. The source receipt binds18 producer
sources/30 files and the checked plan. Both native freeze and qualification
require it; stale source, plan, receipt or provenance refuses before run setup
or native readback. The scoped command runs the actual producer, records
`native_qualification:false` and establishes no new PG/native outcome.

Replay the retained parser controls in a fresh target directory:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/prune_adjacent_reader_controls.py --retained-controls target/FRESH-adjacent-controls
```

This import-safe command authenticates all nine prior raw logs, exercises two
synthetic source populations and preserves the complete original eight-fault
falsifier block plus unchanged native/focused reader predicates. Sixteen sources
and28 bound files authenticate a fresh canonical report; failures stay
unqualified and existing reports refuse overwrite. Retained mode needs no old
focused bank and records `native_qualification:false`. Full freeze, launch and
qualification require the default full-mode report, exact current population
sources and original focused87 readback. They bind that report and all its
producers to the same plan receipt. Retained-only reports refuse this join.
These checks establish no new native outcome or full historical replay.

Regenerate the original plan under ignored target storage:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/prune_adjacent_expected_sources.py target/FRESH-adjacent-plan/plan.json
```

The standalone foundation authenticates nine complete prior raw logs before
framed parsing, preserving intervening diagnostics and all220 prior names. It
enumerates named DOC0301 inbox12/work28 populations, including both registered
support modules in four-file source provenance. All11 suites/260 names and
23,635 serialized bytes reproduce without a catalog input. Fifteen producer
sources plus paired receipt/data and nine raw inputs bind26 files. Saved paired
custody and matching JSON stdout record `native_qualification:false`; readback
recomputes source/input identities and exact data. Missing/changed inputs,
provenance, data or receipt refuses; partial preparation stays unqualified and
existing paths refuse overwrite. This command starts no compiler or native
listing/PG run. Freeze, collector, qualifier and retained controls consume this
custody, as do the downstream selectors. The derived catalog is untracked and
ignored; required retained raw/named-source inputs and strict refusal behavior
remain. Current-file removal does not purge old Git blobs or establish full
historical replay; history restoration/remediation remains separately owned.

Current method and limits: `docs/decisions/2026-10-24_prune-caller-coordination.md`.

#### Prune's retention-window limits

DOC-0302 qualifies the original window behavior separately from caller ordering.
All 12 existing inbox tests pass; seven new public HTTP cases produce four
passes and three exact desired failures. Ages of `0` and `60` seconds remove one
eligible acknowledged row. `86400` seconds returns a measured no-op on the
two-hour-old fixture. A negative age returns `400 invalid_command` with its
allowed admission receipt and no administrative effect.

The original unchecked duration/date calculation has two distinct overflow
failures. Ages `9223372036854775807` and `9223372036854775` seconds panic their
request handler and lose the HTTP response. An age of `315360000000` seconds
fits Chrono but produces a cutoff PostgreSQL cannot represent; it returns
`500 dependency_unavailable`. These three requests commit no admission or
effect and leave the target unchanged. Every valid follow-up succeeds. Old
quarantine evidence, source authority and tenant epochs remain exact.

The complete 19-test result is 16 passes and those three failures, with no
ignores, filters or warnings. Native closure and public restoration of all
519 original inputs are verified; the stopped failure fixture is retained.
This stored-state checkpoint establishes no node, provider, journal or billing
execution outcome. Reproduction, observer correction and limits:
`docs/decisions/2026-10-24_prune-window-baseline.md`.

Recover that original source and patch in the current checkout:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/prune_window_recipe.py target/FRESH-prune-window/baseline.patch
```

The generated source-tree archive is removed and ignored. All seven maintained
scoped entries run with permanent absence, passing 82 public Git source states
plus frozen observer checks. Generated copies stay under ignored target storage.
Full historical native restoration remains separately owned and unclaimed.

The recipe recovers the exact 169-line module from authored R0758 and registers
it against DOC0301. All seven original requests, recovery and assertions survive;
later state/BC/codec controls are excluded. It reproduces the 7,530-byte published
patch and 7,532-byte executed form, differing only in two blank-context spaces.
Six complete published-patch source states pass. Fresh ignored destinations
refuse overwrite. This establishes source/archive mechanics, with no new Rust,
PostgreSQL or full historical replay. Repair/publication archive migration is
complete; historical build/schema/raw/native-bank restoration remains separately owned.

Prepare both checkpoint archive forms independently of old native banks:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/prune_window_checkpoint.py --source-only target/FRESH-prune-window-checkpoint/source.json
```

This checks six complete source states for each form, 12 in total, and records
unchanged source fingerprints and guarded target custody. Failure remains
unqualified even after published success; existing outputs refuse overwrite.
Full seal now regenerates the executed archive, and restore follows the checked
bank entry. Existing replay custody refuses before any new preparation writes.
Invalid/conflicting usage exits 2 without a traceback. Original input/native
prerequisites and historical observer/publication joins remain separately owned;
this establishes no full seal, Rust/PG result or native-bank replay.

Recheck the retained original cases without a native replay:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/prune_window_readbacks.py --retained-controls target/FRESH-prune-window-readbacks/source.json
```

The reader derives19 expected outcomes with the three original failure judgments
from authored source, without reading the stored catalog. It requires complete
raw, outer, result and actual tool identities, all seven original state/recovery
and diagnostic predicates, and fifteen copied refusals. The whole control body
and entry bridge are checked against frozen V2, keeping V1/V2 identities distinct.
A fresh receipt binds16 producer sources/24 files and records
`native_qualification:false`; readback rechecks the source, pair, report and
all outcomes. Existing outputs refuse overwrite and failures stay unqualified.
Old banks/reports remain unchanged. No PG/compiler, observer mutation, closure
or full historical join follows. The baseline guide gives required retained inputs.

The original 19-name catalog is now untracked/ignored. Its three original failure
judgments remain explicit authored rules; source regeneration reproduces all
1,114 bytes. Five source/readback entries pass with permanent absence, preserving the
seven cases/15 faults, four frozen observer forms/five faults and18 source Git
states. Six historical defaults refuse before mutation; old banks stay immutable.
This closes all ten reviewed catalogs, with no new native qualification or
history purge. The guide also provides the standalone window-original source
profile; use the custody command below for all five complete consumer bridges.

Prepare checked original-window expectations without retained raw input:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/prune_window_checkpoint.py --expectations-only target/FRESH-prune-window-expectations/source.json
```

This preserves all19 names, three authored failures and1114 serialized bytes,
with21 producer sources/24 total files. Complete source bridges retain the
collector, checkpoint, reader, observer and final bodies apart from declared
custody/CLI changes.
Fresh receipts require unchanged producers, canonical pair/self bytes and no
overwrite; `native_qualification:false` establishes no compiler/PG/native result.
Full seal retains519 original/520 candidate inputs,20 historical archives and
public replay, and binds the checked receipt plus exact named suite. Existing
native/replay custody refuses before new preparation. Collector validates before
setup/launch, the full-bank reader before raw/report access, and restore before
source/inverse access. Empty source/history/producer collections refuse. Old
banks lacking checked custody stay immutable and refuse. Full historical
restoration remains separately owned.

Normalize the archive into fresh ignored output:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/prune_window_publish_archive.py --source-only target/FRESH-prune-window-publication/publication.json
```

The shared writer preserves the executed form and emits the exact published
bytes at a distinct target path. Its original two-marker inverse and four faults
remain exact; six complete copied states check output beyond reconstruction's
12 states. The receipt records actual streams/statuses and unchanged sources.
Existing outputs refuse overwrite and failed publication remains unqualified.
Generated files stay unstaged, so the historical staged-file preflight is removed.
This verifies archive/source mechanics, with no Rust/PG outcome or full native
publication/final join. Full historical retrieval remains separately owned.

Recover the frozen observer sources:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/prune_window_qualify_observer.py --source-only target/FRESH-prune-window-observers/source.json
```

This derives the reader/checkpoint V1 and V2 forms from authored DOC0302 sources
and six literal transformations, without executing historical Python. Exact
source roundtrips, the unchanged reader state/admission prefix and five copied
faults pass. Fresh source images and fingerprints stay ignored; existing
receipts refuse overwrite and failures stay unqualified. It reads no archive,
raw log or native bank and changes no current source. The default historical
mutation path additionally requires exact frozen V1 source and all original
native prerequisites; later source refuses before mutation. This is source
verification only, with no new native outcome.

Check the final reader's current source/publication prerequisites:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/prune_window_final.py --source-only target/FRESH-prune-window-final/preflight.json
```

The final reader runs the real publication/source producers and checks their
archive pair, executed backup, complete copied replay and four frozen observer
images. Exact two-marker restoration, 18 successful Git states, four publication
faults, five observer faults and unchanged producer fingerprints are required.
Fresh receipts and stdout explicitly record `native_final_join: false`.
Existing receipts refuse overwrite; failed final binding remains unqualified
even if both inner producers passed. No native/raw/closure evidence is consumed.

Full mode retains its original input/source/native/tool/closure and six-fault
guards. Archive/publication records and observer copies require checked target
custody. V1 is derived from frozen DOC0302 source; the reader executed against
native output must match frozen V2 exactly. Existing final evidence refuses
before bank reads or execution, and absent native custody stays absent. The
full historical join remains unavailable/unclaimed pending owned restoration;
source-only success does not relax that contract or modify old native banks.

The historical correction now authenticates checked original-window expectation
custody immediately after its native bank read, while retaining the exact frozen
V1 prerequisite before that read or any mutation. The final join authenticates
that same custody before raw/runtime reads, retaining its existing-final guard,
exact frozen V2 reader, inverse/source/publication/closure and six copied faults.
Complete whole-module bridges against POL0058/POL0059 permit only the declared
lazy import and early population injection. The expectation receipt now binds
21 producer sources/24 total files across all five consumers. Source-only
observer/final modes keep their existing frozen/archive scope and do not invoke
those historical paths. Old banks/reports stay immutable; the current reader is
not substituted for frozen V2 and no historical mutation/join is renewed.

R0758 implements checked duration construction, checked date subtraction and a
UTC database timestamp bound. It preserves the negative-age message and uses
`400 invalid_command` for other unsupported ages, with message
`min_age_seconds exceeds the supported retention window`. An eligible invalid
request retains its allowed admission receipt and records no administrative
effect. Validation precedes deletion; caller eligibility still precedes it.

For example, an ordinary `min_age_seconds: 3600` keeps the existing hour-old
retention rule. An unsupported `min_age_seconds: 315360000000` now takes the
controlled refusal path. Large supported ages remain permitted; there is no
new business retention cap. The existing delivered-count wire field means
acknowledged rows removed, and the total sums all three class counts.

Strict all-target server lint and formatting pass. Library regression passes 294
tests with the same four default ignores and all 298 exact named outcomes. The
new unit verifies the arithmetic edges, finite floor and both microsecond sides,
plus BC formatting and roundtrip.

The current integration diagnostics retain the original signed-millisecond
duration limit for comparing historical results. They use checked UTC for
date output and exercise PostgreSQL's finite floor through the Time binary
codec. The public retention calculation applies its checked date and storage
ranges to the requested age.

The public PostgreSQL run passes all 136 tests: 21 inbox, 28 work and 87
administrative-effect controls, with exact names and no failures, ignores,
filters or warnings. Independent readers verify eight complete window/recovery
states. The three formerly unsafe values now return `400` with allowed admission
receipts, no effect and no target change. Quarantine and source authority stay
unchanged; every valid follow-up succeeds. A supported
`min_age_seconds: 100000000000` returns `200` with a BC cutoff and no deletion
on the two-hour-old fixture.

The exact database floor round-trips through the binary timestamp driver;
the preceding microsecond returns SQLSTATE `22008`, and a healthy query follows.
Complete source/raw output and sampled process/socket closure are verified;
the successful fixture is removed. These stored-state controls establish no
node, provider, journal or billing execution outcome. Method and limits:
`docs/decisions/2026-10-24_checked-prune-windows.md`.

Regenerate the historical expectations without their old JSON catalogs:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/prune_window_repair_prepare.py --expected-only target/FRESH-prune-window-expectations
```

The writer derives the21/28/87 PG populations from named Rust sources and authored
all-pass rules. Library generation requires the exact retained24,667-byte
`target/peer_plain_replay_r0753/repair/library.log`:297 prior outcomes with293
passes and four existing ignores, plus the named source's range-edge expected
pass. It authenticates the full input and unchanged framing; no new ignored
outcome is invented. Missing or changed retained input refuses, and historical
retrieval remains separately owned. PG can be generated independently without
that native input using the `pg` profile of
`docs/tasks/artifacts/peer-collab/prune_window_expected_sources.py`.

The fresh directory holds exact historical `pg.json` and `library.json`, paired
source receipts and an outer receipt matching JSON stdout. Eighteen current
producer sources and complete authored/native-input provenance remain checked;
existing, linked or altered custody refuses. A failed library generation leaves
the outer writer unqualified even if PG succeeded. All receipts explicitly
record `native_qualification:false`. The writer preserves current Rust and old
proof banks, and writes only under target. Shared Rust/adjudication consumers
now use checked target library custody. Both derived repair catalogs are untracked
and ignored; regenerate them only beneath target.
No new repaired runtime result follows from generation.

Check the seal or qualifier's complete expectation subset:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/prune_window_repair_prepare.py --expectations-only target/FRESH-prune-window-seal/custody.json
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/prune_window_repair_verify.py --expectations-only target/FRESH-prune-window-reader/custody.json
```

Each runs the actual writer and original-window source producer, preserving
the original19 names/three expected failures alongside repaired PG136/library298.
Twenty-four current sources, all saved/paired receipts and exact suite binding
are checked; full sealing pins33 expectation-related files, including retained
raw. Full sealing refuses existing native banks before generation. Changed input, sources,
data, receipt layers or expected suites refuse and failures stay unqualified.
Full seal/qualification use these checked values while retaining their source,
actual result, raw, calendar/state/codec, completion and native prerequisites.
The original completion predicate is unchanged; the Rust predicate receives
its checked map with the fixed-path read removed. Shared copied gate functions
remain exact. These scoped commands require retained raw, launch no Rust/PG,
preserve current source/old banks and record `native_qualification:false`.
They establish no complete historical seal or new native outcome.

The collector and retry verifier expose the same bounded preflight:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/prune_window_repair_run.py --expectations-only target/FRESH-prune-window-collector/custody.json
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/prune_window_repair_retry_verify.py --expectations-only target/FRESH-prune-window-retry/custody.json
```

Version-2 custody also checks the collector's exact undecorated hash/save helpers
and all18 original native statements against named R0758 source. Imports must
match the original declarations plus only the custody dependency; undeclared,
duplicate, missing or rebinding imports refuse. The whole new main function is
a fixed delegation to the checked custody helper, which owns scoped/native
dispatch. A no-op, bypass or extra entry statement refuses. The bounded bridge adds
one expectation guard after bank loading and changes its terminal process exit
to a return. Importing the collector reads no native custody and starts no job.
Native launch refuses stale or changed expectations before environment/run setup;
all original sampling/raw/exit/cleanup behavior remains. Retry verifies both
banks and the same expectation receipt before lifecycle evidence, preserving
its original interrupted-exit/source/group/retained-file/inverse requirements.
The scoped modes need the retained library raw but signal no process and launch
no Rust/PG. Old banks and current source remain unchanged; full historical retry
remains separately owned. Shared Rust integration is described below.

Check shared Rust source/library custody independently:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/rust_gate_expected_sources.py target/FRESH-rust-source/source.json
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/prune_window_repair_rust_gates.py --expectations-only target/FRESH-window-rust/source.json
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/adjudication_repair_rust.py --expectations-only target/FRESH-adjudication-rust/source.json
```

Version-2 shared custody permits only the exact declared outer entry bridge in
named DOC0305's controller. Its entire preceding source and the `main`, `pin`
and `verify` function texts copied into adjudication remain exact. Decorators,
duplicate/async/class overrides, rebinding and changed function text refuse.
The bridge checks custody before calling the unchanged controller. It generates
the exact298-name library map from authenticated retained raw and the declared
source unit, without the stored catalog. Twenty-seven producer sources and the
canonical source/paired receipts, data and retained raw bind31 files. Missing
input, changed source or custody refuses; partial preparation stays unqualified.
JSON stdout matches the fresh saved receipt. These modes invoke no controller
or Cargo and record `native_qualification:false`.

Both native seals bind this source receipt and exact library map. Window entry
also requires its independently checked PG/library custody to agree. Adjudication
checks its separate PG archive/registry custody before observer/run setup,
qualification, closure and final join. All original gate, command, environment,
raw, completion and native prerequisites remain required. Old banks lacking the
new custody refuse; they are never rewritten to imply a new historical result.

Exercise all fifteen retained Rust faults without a new native run:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/adjudication_repair_rust.py --retained-controls target/FRESH-adjudication-rust-controls
```

This requires five fully pinned prior R0758 records/logs and the library
producer's original297-name raw input. Synthetic path/environment/completion
framing exercises the unchanged predicate and all fifteen original falsifiers;
semantic faults refresh altered raw pins. The fresh report binds source/library
custody, producers, retained inputs and copied rows/source, and explicitly claims
no current Rust outcome. Readback reruns those checks and authenticates the
saved receipt using sorted keys, so parsed stdout and reordered dictionaries
verify identically. Missing inputs, changed framing or partial failure cannot qualify;
existing directories refuse overwrite. Full historical/native replay remains
separately owned.

Recover the repair's original archive and matched module in the current checkout:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/prune_window_repair_prepare.py --source-only target/FRESH-prune-window-capture/source.json
```

This reproduces the exact 7,530-byte patch and 6,643-byte original module under
target, verifies both archive forms through 12 source states, and records checked
capture custody plus unchanged source fingerprints. Failed capture remains
unqualified; existing outputs refuse overwrite and invalid/conflicting usage
exits 2 cleanly. Full preparation keeps its original source/native prerequisites
and verifies the regenerated replacement among 21 archive identities. This is
capture only, with no full bank, source inverse or new Rust/PG result. Historical
restoration remains separately owned.

Check the exact named DOC0302/R0758 source pair:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/prune_window_repair_source.py --from-git target/FRESH-prune-window-identity/source.json
```

The original predicates and eight copied faults remain exact. This mode
regenerates capture and verifies the source inverse, then checks complete source
bytes and file extent through four copied Git operations. Capture has its separate
12 states. Actual streams/statuses and unchanged source fingerprints accompany
the fresh receipt; failure stays unqualified even after capture success. Existing
receipts/copies refuse overwrite. Default mode requires current capture metadata
and exact current source, preserving incompatible or completed old custody.
This is source/Git verification, with no new Rust/PG outcome or full native
qualification. Historical observer/publication joins remain separately owned.

Recover the common nine-suite expected selection without old native banks:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/adjacent_selection_source.py target/FRESH-adjacent-selection/selection.json
```

This source/input preflight projects all220 names in the original suite order
from the checked eleven-suite plan. It requires nine authenticated raw logs and
four named source files; twenty current producers and32 files bind its plan
pair, raw inputs and canonical report. Saved receipt and stdout agree, every
map/source/input/pair/self/provenance mismatch refuses, and failed preparation
stays unqualified. Existing paths refuse overwrite. It reads no old native bank
and starts no compiler, observer or PG, recording `native_qualification:false`.
Both preparers now expose this bounded mode directly:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/prune_window_confirmation_pg_prepare.py --expectations-only target/FRESH-window-adjacent/selection.json
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/adjudication_adjacent_prepare.py --expectations-only target/FRESH-adjudication-adjacent/selection.json
```

Version2 binds both complete collector and qualifier module ASTs to named
DOC0303/DOC0307 sources, permitting only the selection import and immediate
post-bank guard. Each original18-statement native collector and every qualifier
predicate/entry remain intact. Full preparation binds the identical selection
receipt/map and all32 selection-custody files among its full provenance.
Launch checks this before environment or before-runs setup; qualification checks
it before old evidence/reconsumption.
Missing/stale/v1 or changed map/source/receipt/provenance refuses. Original full
source/raw/reader/native/closure/reference prerequisites remain; adjudication
also independently checks Rust custody during retained repair reconsumption.
Its collector/closure scope inverses remain exact. Old banks and the historical
window observer correction stay immutable; current source checks do not renew
that old report or establish full historical/native replay.

Nine adjacent PostgreSQL suites also pass all 220 tests on the committed
checked-window source, with their exact names and no failures, ignores, filters
or warnings. They cover enrollment, the node channel and replacement, retirement,
authority and guarded transactions, command APIs and ordering, and MCP writes.
These outcomes are separate from the focused 136. All recorded runtime inputs
stay unchanged; complete output, sampled process/socket closure and successful
fixture removal are verified. The subsequent complete API-reference refresh
and cross-crate link qualification are recorded in
`docs/decisions/2026-10-25_checked-prune-reference.md`. Method and limits:
`docs/decisions/2026-10-24_checked-prune-adjacent.md`.

The separate original caller producer and its scope remain in
`docs/decisions/2026-10-24_prune-caller-retirement-baseline.md`.

### Adjudication's caller-lifetime baseline

DOC0305 rechecks the unchanged operator-adjudication writer on named source
c77b0cd2. A Role in B holds finite TenantAdmin authority issued by A. The request
records a verdict for a stored open attempt belonging to A's node.

| Caller order | Observed current-original outcome |
| --- | --- |
| Live caller | `200` with A's receipt; stores `failed_known` and the submitted reason. |
| Retired before a fresh request | `403` without A admission, effect, receipt or target change. |
| Retirement commits while A's request waits for its target guard | B retirement finishes; release lets A return `200` and store the verdict under the retired caller. |
| A is admitted first and held at its effect INSERT | B retirement finishes while A remains held; release lets A commit the verdict with its receipt. |

The suite has all 91 exact names: all 87 prior tests pass, the live/fresh cases
pass, and the two desired race assertions fail. Independent checks qualify all
four before/during/after records, actual waits and committed retirement,
receipt/actor/grant/parent/clock bindings and exact operator-row changes.
The original source retains only A's Shared target scope; the caller repair
follows in `PEER-COLLAB.4.3.2.2.2.3.20.6.4.5.2`.

Regenerate the original 629-line module and 25,267-byte published patch directly:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admin_adjudication_recipe.py target/FRESH-adjudication-recipe/baseline.patch
```

The R0759 authored prefix is unchanged before later Shared-holder controls.
The recipe uses DOC0304 registration source, reproduces the original seven-
character Git indexes and checks six complete source/file states. It needs no
stored archive and qualifies source/mechanics only, with no new Rust or
PostgreSQL result. The old archive is untracked and ignored; current consumers
regenerate it under target.

The original BASE predates R0759, so its ancestry cannot supply that later
fixture. To retrieve from a preserved later history without changing HEAD:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admin_adjudication_recipe.py --source-history FULL_COMMIT target/FRESH-adjudication-history/baseline.patch
```

Use the full lowercase identity of an available history tip containing both
named DOC0304 and R0759 unit/leaf subjects. The default is HEAD. Resolution pins
one tip, requires one exact match per subject and records all three revision
identities; absent or ambiguous sources refuse without searching other refs.
The same original source and patch bytes and all six standalone states pass
with explicit later history. Native preparation still requires its original
BASE and complete historical banks/build inputs. That guard is unchanged;
explicit retrieval establishes no new native result or full historical replay.

Alternatively, prepare through the original broad-source projection:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/adjudication_baseline.py --source-only target/FRESH-adjudication-source/source.json
```

The frozen lexer is selected by DOC0304's complete unit/leaf subject and checked
against all 9,728 original bytes and their SHA-256 before selecting the same six
pure helper functions. Historical module-level output writes are never run.
Unavailable or changed lexer source refuses. This active source lookup no
longer depends on the old commit spelling; full native BASE guards and old bank
identities remain unchanged.

The current mode regenerates source, uses the frozen original lexer, and
reproduces all 23,758 formatted bytes. It then runs the actual baseline writer,
producing the exact 25,267-byte patch under target storage and retaining the
native diff status and raw output. Six original-source states, rustfmt and six
output states pass. The outer receipt fingerprints source/expectation inputs,
records separate projection/output custody and derives the planned 91-name map.
It needs no old proof bank and modifies no production source. Every baseline
archive reader and sealer now checks the bank's target path and fingerprint;
the sealer also binds the writer's source images, raw outputs and actual diff
receipt. This is source/projection/formatting/archive verification, with no new
Rust/PostgreSQL result or full historical seal/replay. Old banks stay immutable.
The generated adjudication patch is untracked and ignored; regenerate it under
target. All seven maintained scoped entry points work with its old source-tree
path absent. Full historical source/raw/schema/native-bank restoration remains
separately owned.

The prior87 all-pass outcomes now regenerate from named R0757 source through the
prune-repaired profile, preserving all6632 bytes and sorted order. The source
receipt records predecessor_source and binds26 producer sources plus paired
data/self files,28 files total. Readback verifies membership, authored outcomes
and complete data/self identity; no stored predecessor catalog is read. The
derived91-name map preserves the original two adjudication failures and order.

Full preparation records the same custody in the original source record and
native bank. Original/restored checks require nonempty typed pin collections
and authenticated predecessor producers. Native launch/seal/qualification/final
joins also require the exact checked91-name suite; an original record without
suites cannot authorize native launch. Closure verifies that bank before writes.
The former empty-collection verifier now refuses. All source/runtime/archive/
raw/tool/control/closure checks remain, old banks stay immutable, and historical
population/build restoration plus fresh native qualification remain deferred.

Run the copied replay controls independently of old native banks:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/adjudication_replay_controls.py --source-only target/FRESH-adjudication-replay/controls.json
```

This regenerates the original archive and authenticates the named source images.
Seven actual Git operations accept the positive, detect wrong selected order and
omitted module after Git applies them, and reject the malformed hunk with exit
128. The receipt records separate reconstruction and copied-control results plus
unchanged source fingerprints. Failure remains unqualified; existing receipt
paths refuse overwrite. It establishes no Rust/PG result or full post-native
join. The default historical mode still requires its original native/source/tool
prerequisites and now checks the bank's guarded target archive.

These fixtures record a stored administrative verdict. The attempt stays open;
a node applies it at its next handshake as described in [the operator
workflow](node-channel.md). No provider runs or node journal is applied by these
cases. Their budget snapshots cover empty collections for an otherwise unused
fixture thread and establish no real work reservation or global accounting.
All other bounded target state stays unchanged.

Full output and the immutable original/current-base replays remain retained.
Native process/port/fixture closure and six public Git operations restore all
520 original inputs and remove the temporary module. Copied state, protocol,
completion and replay faults refuse, including valid Git patches with the wrong
payload. The P1 repair has a separate checkpoint. Method and limits:
`docs/decisions/2026-10-25_adjudication-caller-baseline.md`.

### Adjudication's caller coordination

R0759 implements retained caller coordination using the same principal-route
pattern as prune. The final decision holds Shared scopes for the target and
each distinct acting-role identity/retirement tenant. After waiting, it reloads
the route and checks binding and retirement before admission. Minimal routing
and the final decision consume one 15-second writer budget. A Human keeps its
direct Shared target acquisition.

A queued caller that has retired receives `403` without an
admission or authorization receipt. Changed caller binding receives `409` with
inspection guidance and no receipt. An earlier admitted action retains its
caller scope through commit, so retirement must wait. The original verdict,
reason, target selection, receipt, effect and open-row behavior are preserved;
the node still applies the recorded verdict at a later handshake.

The source comparison confirms the admitted body, neighboring writers and HTTP
handler are unchanged; copied source/state/framing controls pass. The permanent
fixture retains the four qualified original cases and adds Human, same-tenant
Role and foreign-caller Shared compatibility with explicit caller-tenant data.
The focused native run passes all 94 tests. Four lifetime records and three
Shared records qualify, including queued refusal and retirement waiting for an
earlier admitted action. Native process, socket and fixture closure pass.
Strict all-target lint, the exact 298 library results (294 passes and four
unchanged ignored tests), formatting and both native closures pass.

Nine adjacent PostgreSQL suites also pass all 220 original named tests: node
enrollment, channel and replacement; retirement, authority and authority
transactions; command API, command ordering and MCP writes. There are no
failures, ignored or filtered tests. The full raw outputs, unchanged 521
runtime inputs and 22 historical archives qualify, and sampled native process,
socket and fixture closure pass. The focused 94 and Rust checks above reconsume
separately; this is no additional execution of those gates. The combined
reference check separately covers the full book/API file graph, local file-link
coverage and the caller route/error conversion in generated source. These
checks retain their own source bank and native result.

The maintained fixture writer can reconstruct the94-name expectation from
named R0759 Rust sources and authored all-pass rules:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/adjudication_repair_fixture.py --expected-only target/FRESH-adjudication-registry/expected.json
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/adjudication_repair_controls.py --retained-controls target/FRESH-adjudication-controls
```

The first command needs no old JSON catalog or native report and writes exact
historical bytes plus a checked source receipt. The second requires the retained
original four lifetime records and uses the named fixture with a fresh checked
registry. It preserves all19 state and ten framing faults, three synthetic
Shared positives and the refusal of both unsafe lifetime states. Source/input
changes, altered data/receipts and existing output custody refuse; failures stay
unqualified. These commands preserve current Rust and old proof banks, and
explicitly establish no repaired native outcome. Default fixture preparation
retains its exact original source/native prerequisites; default controls read
its target registry pair. The generated catalog is untracked and ignored;
regenerate under target. These commands and the worker preflight below pass with
permanent catalog absence. Old historical bank restoration remains separately
owned; the earlier native qualifications above are historical.

Prepare the original archive used by repair capture:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/adjudication_repair_prepare.py --source-only target/FRESH-adjudication-capture/source.json
```

It regenerates all 25,267 bytes and six complete Git states without old native
banks/logs, retaining a fresh ignored source receipt. Full capture replaces the
specific blob with guarded target custody and preserves 22 archive identities;
its other 21 archives, named source inputs and native baseline prerequisites
remain strict. Existing bytes must match fresh reconstruction and are never
overwritten. Check the current repair worker separately:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/adjudication_repair_pg.py --source-only target/FRESH-adjudication-worker/source.json
```

This regenerates the archive and 94-name source registry, verifies both target
identities and checks the four copied repair collector functions against
DOC0305 with the exact archive and registry guard substitution. It also checks
the baseline collector against the reviewed R0093 source, including its
predecessor, bank and archive guards. The baseline's original collection loop,
hash and save functions still match DOC0305 apart from the archive guard. The
source receipt records both reviewed revisions. The worker, seal, qualification and
closure check the bank's target archive, complete registry source receipt and
exact expected suite. Seal also joins fixture generation and qualified default
controls with the current fixture, retained report and unchanged producers;
bounded named-source controls cannot substitute for full preparation.
Bad/conflicting usage exits 2 without a traceback. Source-only
preflight launches no PG and qualifies no new native bank, full seal, capture or
PostgreSQL result. Other historical restoration remains separately owned.

The adjacent and reference preparers can recover their archive custody alone:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/adjudication_adjacent_prepare.py --source-only target/FRESH-adjudication-adjacent/source.json
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/adjudication_reference_prepare.py --source-only target/FRESH-adjudication-reference/source.json
```

Each regenerates the exact original archive and six source states, materializes
a guarded target entry and records unchanged producer fingerprints. Full modes
replace only that inherited identity while preserving all other 21 archive
comparisons and native/source/reference prerequisites. Archive-only success
establishes no complete historical bank, native reconsumption or reference,
Rust or PostgreSQL result. Existing receipts refuse overwrite and failures stay
unqualified; old banks remain immutable.

Current method and limits:
`docs/decisions/2026-10-25_adjudication-caller-coordination.md`.

### Retiring a role

```text
POST /v1/admin/roles/{role_id}/retire    retire a role: gone for good, never undone
```

A role that is only away keeps everything waiting for it. A role that is gone
for good is **retired** by its tenant's administrator, with a reason, in a body of
`{"tenant_id": "ten_…", "reason": "…"}`. Nothing infers that a role is gone from
a long silence: only the tenant knows, so only the tenant declares it
(`docs/decisions/2026-10-02_gone-is-a-retired-role-declared-by-its-tenant.md`).

Retiring is one transaction under the tenant's **exclusive** guard, as revoking a
node is, because it revokes authority: the role is recorded as retired. In
that tenant, active grants for the role and active certificates for its execution
node are revoked. The tenant's revocation epoch advances once, and
the effect records `role_retire` with the reason.
A grant stored by another tenant can remain active; retirement is also a
principal-liveness rule. The early HTTP gate refuses an already retired role,
and each ordered write needs its own retained coordination and post-wait check.
The [foreign closing-principal baseline](recruitment.md#closing-principal-retirement-baseline)
qualifies two historical R0733 races where close commits after retirement.
The retained R0734 repair now guards the caller's identity/retirement scopes
through commit and checks retirement after waits, before close admissions.
Earlier close orders retirement behind it; queued retirement refuses403 without
new admissions or a panel. All274 PG controls/strict lint/library293 with four
unchanged default ignores pass under `PEER-COLLAB.4.3.2.2.2.3.18.2`.

It is permanent. No route un-retires a role, and nothing brings it back:

- an enrollment token for its node is refused (409), and a token issued before
  the retirement is refused when it is redeemed, in the node's enrollment audit;
- enrolling a role by its name is refused (409) instead of replaying the retired
  role; a new role takes another name.

A mistake is recovered by enrolling a new role. The role keeps its id, because
threads, messages and records name it. Only a role can be retired: a person who
leaves has their grants revoked, and retiring a person is built when a tenant
first needs it.

| Request | Result |
| --- | --- |
| An eligible administrator retires an enrolled role | 200 with `retired_at`, `revoked_grants`, `revoked_certificates`, `quarantined_work` and `threads_removed`; the effect records `applied`. |
| The same role is retired again | 409 with a fresh request receipt and administrative `no_op`; cleanup retries any remaining open invitations/seats and reports removals newly applied in this pass. |
| The role is missing, or belongs to another tenant | One identical 404, with the effect recording `refused`/`not_found`. |
| The role id is malformed | 400 before the admission. |
| The caller does not administer the named tenant | 403 with a denied admission; no retirement effect or domain change. |
| The reason is blank, over 1 024 bytes, or carries a control character | 400 before any effect is recorded; the admission still commits. |

Presence reads `retired` for the role's node from the moment it is retired
([the node channel](node-channel.md#presence-has-eight-states-and-busy-held-and-retired-are-three-of-them)).
The HTTP retirement middleware refuses a role principal whose retirement is
already recorded when that early gate reads it, with `403 unauthorized` before
the route runs. Call responses also recheck retirement after acquiring retained
tenant guards, including through the Rust MCP response core. This does not yet
qualify every write after a wait: profile-write ordering and MCP proposal
identity checks remain owned by `PEER-COLLAB.4.3.2.2.2.3.15` and `.3.17`.
Their post-retirement effects have not been established by runtime controls.
The foreign-administrator retirement controls below distinguish the original
gap from the bounded administrative repair, whose retirement suite is
qualified alongside all ten selected PostgreSQL suites, strict lint and library
checks. The remaining writer and post-commit settlement census
is recorded by `PEER-COLLAB.4.3.2.2.2.3.20.3`, with concrete follow-up owners
`.20.4`–`.20.9` below.
A message to it is answered `410 recipient_retired`, an invitation naming it is
refused, and a call opened afterwards offers it nothing.

Retirement has these effects where the people waiting already look. Thread
cleanup runs after the administrative commit, from the original applied
retirement proof; the contract and qualification are explained below:

| What waited | What happens | Where it shows |
| --- | --- | --- |
| A pending invitation, or a seat, in an open thread | cleanup applies `thread.remove_participant` through the shared thread path, attributed to the original administrator with an explicit retirement cause | a successful removal records `thread.participant_removed`, and the role reads `revoked` there |
| Work its node waited for or held | set aside, with the reason `role_retired`, so it no longer counts toward the node's backlog | the node inbox's inspection names the reason |
| An unread message | nothing is rewritten | the sender's view reads `recipient_retired` |
| An offer on an open call | nothing is written | the role reads `retired`, so it is never eligible when the call closes |

The answer counts `quarantined_work` and removals newly applied in this pass as
`threads_removed`. Replays and domain skips count zero. Retirement commits before
the thread removals; each removal commits independently. A repeat retirement
returns409 and tries remaining open invitations/seats again. It has its own real
admission/no-op effect and receipt; cleanup keeps the original retirement cause
and actor. Old denied keys remain unchanged and do not block the new causal
intent. A later storage failure reports incomplete cleanup with the request's
real authorization header; it does not undo retirement or earlier removals.

### Foreign-administrator retirement baseline

The trusted public Rust grant service can issue a finite A `tenant_admin`
grant to a real role enrolled in B, under A's actual enrolled human and allowed
parent boundary. A live HTTP request from that B role retires an A target and
records the exact grant/boundary admission and applied effect. This is a
qualified development fixture; it establishes no untrusted HTTP issuance.

At the R0736 base, four controls distinguish the authority premise and the
ordering gap:

| Order | Observed result |
| --- | --- |
| Live B administrator acts in A | A200, target retired, one admission/effect, A epoch advances once. |
| B retires its caller before a fresh A request | A403 unauthorized; no A admission, effect or epoch change. |
| A passes middleware, queues at A's guard, then B retires its caller | B200 while A is held; A then200 and commits the target retirement. |
| Earlier A action is held at its actual administrative-effect INSERT, then B retirement starts | B200 before A is released; A then200. |

The last two results violate the intended retirement fence. The first lacks a
fresh post-wait liveness check; the second lacks retained coordination for the
caller's B identity/retirement scope. A's foreign grant remains active because
B retirement revokes grants stored in B. PostgreSQL blocker evidence and the
committed during-hold snapshots establish the orders. All eight existing tests
and the two positive controls pass; the two desired race assertions fail.

The R0738 repair collects minimal principal identity/retirement
IDs, retains A Exclusive plus the caller's other scopes Shared, and freshly
checks route and liveness before TenantAdmin admission. Both contexts spend
one 15-second budget for Role callers. Human callers preserve their original
single target Exclusive transaction, since there is no role route to discover.
Pre-admission retirement403 and binding-change409 carry
no fabricated authorization receipt. The corrected-source retirement suite passes
all14 tests: six new controls and the eight existing ones. Profiles passes all188,
including the original queued-decline regression control. All ten selected
PostgreSQL suites pass309 tests with no failures, ignores, filters or compiler
warnings, and the native runner and test database are closed. Strict all-target
server lint passes with `-D warnings`; library293 tests pass with four unchanged
default ignores, and formatting passes. An intermediate run exposed
the draft's unnecessary Human routing context removing the original writer's
Exclusive queue position; it passed187 tests and failed the queued-decline
wait control. The direct Human path is restored, the original control remains
unchanged, and the corrected-source profiles run verifies the repair.

| Order under the repaired writer | Observed result |
| --- | --- |
| A finishes routing and queues its final Exclusive guard behind an A Shared holder, then B retires the caller | B200 during the hold; A then403, without admission, effect or epoch change. |
| Earlier A action is held at its administrative-effect INSERT, then B retirement starts | B's Exclusive guard waits behind A; release yields A200 then B200. |
| Same-tenant administrator retires itself | Exclusive remains the strongest guard; retirement and its admin-grant revocation commit. |
| Eligible caller submits a blank, oversized or control-character reason | Each400 invalid_command retains only its admission; no retirement effect or epoch change. |

The controlled foreign roles have no thread seats or pending invitations.
The source census below records the remaining administrative writers;
post-commit foreign settlement has its own `.20.4` public baseline and repair. These controls qualify the administrative
commit, with actual PostgreSQL wait edges and committed snapshots; they do not
qualify the entire HTTP route lifetime or every authority writer. Binding-change
refusal is conservative source behavior without a runtime route-mutation claim.

The original four-test experiment regenerates from authored R0738 source:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admin_role_recipe.py target/FRESH-admin-role/role.patch
```

It restores the original Exclusive holder and targets the historical retirement
suite. The exact 24,086-byte diff and six complete source-tree states reproduce;
the ignored receipt qualifies source/mechanics without a new Rust/PostgreSQL run.
The named base, complete historical result and source-only instructions are in
`docs/decisions/2026-10-06_role-retirement-can-outlive-its-foreign-administrator.md`
and `docs/tasks/artifacts/peer-collab/README.md`.
The current repair and its qualification are recorded in
`docs/decisions/2026-10-06_role-retirement-retains-its-administrators-coordination.md`.

### Historical post-commit settlement baseline

Before the proof-bound repair, five controls at the R0740 base use real HTTP invitations and acceptance:
one target has a pending invitation in one open thread and an accepted seat in
another. Trusted public Rust issuance gives an actual foreign role finite
TenantAdmin authority under the administered tenant's human and parent boundary.
The same-tenant control gives that authority to the role that retires itself.

| Order | Actual result |
| --- | --- |
| Live foreign administrator | Retirement200 with its stored receipt, removes2, two authored removal events and matching successful keys; both participants become `revoked`. |
| Foreign administrator retired before a fresh request | Retirement403 without receipt or target changes; invitation and seat remain unchanged. |
| First removal held at its idempotency INSERT after retirement commits, then the caller is retired in its own tenant | Caller retirement200 finishes while held; release yields retirement200/removes2 with fresh admissions under the retired caller's surviving foreign grant. |
| First admitted removal held at its event INSERT, then caller retirement starts | Caller retirement200 finishes before release; the earlier thread command retains no foreign caller fence. Release yields retirement200/removes2. |
| Role administrator retires itself | Retirement200 revokes its own grant, but removes0; two denied thread admissions/keys leave the invitation and seat unchanged. |

The suite passes all14 existing tests and both positive controls; exactly three
desired settlement assertions fail, with no compiler warnings, ignores or filters.
The two held cases use actual PostgreSQL blocker edges and committed readback,
not event transaction timestamps as commit-order clocks. The retirement receipt
and administrative act are already committed while those thread events are held.
The nine measured foreign grant fields stay unchanged.

For example, a self-admin's response can report `threads_removed: 0` even though
its pending invitation and accepted seat still exist. Retrying as the tenant's
eligible human returns409 and says0 removed, with an allowed retirement no-op
and authorization receipt. Both participant states and the original denied
keys remain unchanged. The key binds role/thread while its request hash binds
the actor; changing administrators therefore conflicts before a fresh thread
admission. The retirement remains permanent throughout this failed recovery.

The proof-bound cleanup repair `.20.4.2.2.2` owns these measured failures;
their immutable original producer and historical result are preserved.
This baseline restores all temporary Rust and changes no production behavior.
R0738's administrative transaction remains qualified; these results concern the
separate later commands. A storage error there can also leave retirement
committed while returning before the normal receipt header is constructed;
that error-header behavior is source-derived, without a fault-injection result.
The original five-case experiment regenerates without a stored diff:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admin_settlement_recipe.py target/FRESH-admin-settlement/settlement.patch
```

Shared authored setup and preserved original observer/assertion source restore
the old keys and fresh-admission expectations. The exact 19,750-byte diff and six
whole-file states reproduce. The ignored receipt qualifies source/mechanics,
with no new Rust/PostgreSQL run. The named base, original result and native
closure are recorded in
`docs/decisions/2026-10-06_retirement-settlement-re-admits-a-retired-administrator.md`
and `docs/tasks/artifacts/peer-collab/README.md`.

### Accepted retirement cleanup contract

The owner accepted this restricted consequence of committed retirement on
2026-10-06. R0743 implements and qualifies it:34 retirement tests plus108
adjacent PostgreSQL tests pass, with zero failures/ignores/filters; strict server
lint passes and library regression passes293 with four unchanged default ignores. The baseline above describes the preceding implementation, not the
accepted cleanup path.

The server loads the original tenant-bound retirement, its allowed TenantAdmin
admission and matching applied role-retire effect. The role, tenant, time and
reason must agree. The transaction's UTC sample sets the admission, effect and
retirement time. The successful reply returns `retired_at` with `+00:00`.
The retained original source grant must bind that tenant,
boundary and actor; its current status is irrelevant to finishing the already
committed retirement. Missing, malformed, denied, no-op or mismatched evidence
fails closed. This gives the retired administrator no permission for a new
request, another role, another tenant or another operation.

Each fresh thread transaction rechecks this cause after the idempotency wait,
while retaining the administered tenant's guard. The shared domain path locks
and validates the thread: only the named role's invited/accepted participation
in an open thread can become `revoked`. A thread closed or settled since the
scan is skipped. Cleanup dispatches no provider work and creates no fresh
allowance for the original actor. Ordinary participant removal still requires
fresh TenantAdmin admission.

For example, a role administrator with one invitation and one accepted seat
retires itself. Its own grant is revoked by retirement; cleanup then finishes
both removals from that committed cause. A healthy response reports
`threads_removed: 2`. If the second removal fails, the first remains committed
and the response reports incomplete cleanup with the real retirement receipt
and one confirmed removal. An eligible administrator can retry: the request
returns409 with its own allowed administrative no-op receipt and reports one
new removal. Both events still name the original role administrator.

The event retains `actor_principal_id` and `removed_principal`, and adds:

```json
{
  "retirement_cause": {
    "kind": "committed_role_retirement",
    "authorization_record_id": "the-original-retirement-record",
    "tenant_id": "the-administered-tenant",
    "role_id": "the-retired-role",
    "actor": "the-original-audit-actor"
  }
}
```

Those values are the actual typed IDs in a response; the example uses labels
for readability. The stored successful command result contains the same cause.
A retrying administrator does not replace the original actor or cause.

Internal keys are `retirement-cleanup:{role}:{original-record}:{thread}`. Their
hash uses the original principal, so another eligible administrator can trigger
the same intent. Public HTTP/MCP commands cannot claim this reserved prefix.
Legacy `retire:{role}:{thread}` keys, hashes, results and events remain unchanged,
including denials and the original creation times of their stored results.
An older client could already have used the new prefix before
this upgrade: a conflicting hash or result without the required causal metadata
reports incomplete cleanup, rather than overwriting the row, skipping the
failure or treating it as a causal replay. Causal replays revalidate their proof
and original cause/type/thread binding and count zero new removals.

The administrative and per-thread commits remain independent. A failed or
unconfirmed later write requires an eligible recovery request; the reported
count includes only acknowledged new removals. The original failed result is
not evidence that retirement or all thread writes rolled back. The accepted
contract is in
`docs/decisions/2026-10-06_retirement-cleanup-needs-an-explicit-authority-contract.md`.
This bounded cleanup mode establishes no general fresh-command caller-lifetime
guarantee; the wider command census remains `.20.9`.

### Administrative writer retirement census

The retirement repair qualifies its administrative transaction. The separate
census at R0738 identifies17 administrative effect kinds implemented by15
writer entry points and exposed by16 HTTP routes. For example, both grant and
boundary revocation use one writer, while plain and possible-duplicate node
replay use one HTTP route and two writers. These counts cover the closed
administrative-effect vocabulary, not every privileged write in the server.

| Administrative family | Effect kinds | Current foreign-caller qualification / next owner |
| --- | ---: | --- |
| Grant/boundary revocation | 2 | R0745 complete principal guards/fresh eligibility qualified: ten new/26 existing effect controls, 168 required PG tests, strict lint and library regression. |
| Breaker arm/reset | 2 | R0744 original gaps preserved; R0746 `.20.5.3` qualifies complete coordination/fresh eligibility, ten new controls and 192 focused PG tests. |
| Node token, revocation, inbox and attempt administration | 7 | R0747 reproduces both original races in all seven kinds. [Per-verb current qualification](#node-administration-and-a-foreign-callers-retirement) records the subsequent repairs and remaining limits; each writer has its own verification under `.20.6`. |
| Profile attestation/card import | 2 | Both implementations retain distinct caller scopes and recheck retirement before admission; syntax/format smoke check only. Native attestation/import interleavings are deferred to the later batch under `.20.7.1`/`.20.7.3`. Card origin and acting principal remain separate scopes. |
| Federation direction propose/accept/revoke | 3 | All three implementations retain caller enrollment/retirement scopes and fresh pre-admission checks; syntax/format smoke only. Native qualification is deferred to `.20.8.1`/`.20.8.2.2`/`.20.8.2.3`; counterpart time remains separately `.11`. |
| Role retirement | 1 | R0738 administrative commit qualified; R0743 proof-bound cleanup qualified by34 retirement controls/108 adjacent PG, strict lint and library regression. |

A target tenant guard orders changes to that tenant's authority. It does not by
itself retain a foreign caller's identity/retirement scope. Card import also
retains its card's origin scope, which can differ from the acting principal's
tenant. Profile and federation caller-lifetime premises still require their own
live/fresh/queued/earlier controls. The node baseline qualifies original defects;
each corrected writer needs separate ordinary verification. Reconstruct the
original seven-kind experiment from authored sources:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admin_node_recipe.py target/FRESH-broad-node/baseline.patch
```

Shared R0748 helpers and preserved original combined-program inputs restore all
28 cases and 40,715 source bytes. Both exact diff forms and six complete source
states reproduce without reading the archive. The ignored receipt qualifies
source/mechanics, with no new Rust/PostgreSQL replay. All three prune/adjudication
readers now regenerate source; the broad generated archive is untracked and
ignored. The census provides
bounded source evidence and concrete owners, with no wider runtime safety claim.

Retirement and its later thread removals are separate commits. R0741 qualified
foreign/self-admin failures in the former fresh-admission cleanup; R0743 replaces
that path with the accepted restricted retirement cause described above. The
administrative tests with no threads cannot establish settlement. A later
cleanup failure leaves retirement permanent and retains the real request receipt.

Ordinary/delegated thread commands, node transitions, trusted issuance,
message/recruitment/profile self-writes, governance verbs, site-authority
writers and administrative reads are outside this17-kind population. The
adjacent direct-command/non-effect census is `.20.9`; existing profile self-write
`.15`, MCP proposal identity `.17`, hidden-target `.10` and legacy open `.14.5`
retain their owners. No blanket privileged-writer guarantee follows from this
census. R0740 repairs the route classifier's comment/literal/following-item
false credits. This inventory uses reviewed writer calls and declarations;
its gate labels provide no authorization guarantee. Its frozen population and method are recorded in
`docs/decisions/2026-10-06_the-administrative-writer-retirement-census.md`.
That canonical record retains the authored guard/qualification judgements.
Reproduce the separate measured populations without a stored report:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admin_writer_populations.py target/FRESH-admin-populations/populations.json
```

The source recipe recovers the original operation, source/writer and route/writer
sets from the named authored implementation. Its output stays ignored. This is
lexical potential reach, with terminal-name matching for external services;
it establishes no Rust callable binding, operation dataflow, guard retention or
new native runtime qualification.

### Reading the route-admission census

The source census follows call-shaped tokens within API functions and their
declared children, retaining namespaces. It excludes comments, literals,
function declarations and following implementations/test modules. Service
modules stay opaque. For example, a comment saying that a route avoids
`authorize_tenant_admin_inspection` cannot credit that exception; a real
`authority::authorize_guarded(...)` call supplies the pool-authorize convention.

At R0739's source, the corrected instrument keeps140 route keys and73 declared
non-GET verbs. Four read labels change;20 other rows lose spurious closure
counts while retaining their labels. Server behavior is unchanged.

| Read | Corrected source label | Reason |
| --- | --- | --- |
| Metrics and backups | pool authorize | Ordinary own-tenant admin admission; no inspection exception. |
| Breaker inspection | pool tenant-admin inspection | Actual inspection helper; following documentation no longer supplies a thread-command label. |
| Resource inspection | identity only | Identity/reader tenant and tenant-scoped resource read; following create-thread documentation is excluded. |

Reproduce the controls and compare the same named source:

```bash
python3 -B scripts/project_env.py python3 -B scripts/census_admission_paths.py --self-test
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admission_predicate_comparison.py target/FRESH-admission-comparison/comparison.json
```

The result describes potential lexical reach. It does not evaluate Rust name
resolution, branches, conditional compilation, dynamic dispatch or runtime
SQL. A label's reporting priority is not authority strength, and a non-GET verb
is not proof of persistence. Actual guards, fresh admission and commit ordering
need their own controls. The original red producer, all140 rows for both
predicates,24 individual differences and repaired36 ordinary controls are
recorded in `docs/tasks/artifacts/peer-collab/README.md` and
`docs/decisions/2026-10-06_route-gate-labels-require-call-tokens.md`.
The generated historical report is no longer needed in Git. The comparison
recipe re-executes both exact authored predicates on the same source and derives
their eleven-input fingerprints. It recreates every row and before/after pair;
its source comparison does not replay the original red patch or qualify a
native product/runtime. Canonical root-cause witnesses and limits remain in the
linked decision record.

The original red baseline patch also regenerates from authored test source:

```bash
python3 -B scripts/project_env.py python3 -B docs/tasks/artifacts/peer-collab/admission_baseline_recipe.py target/FRESH-admission-baseline/baseline.patch --replay
```

The recipe reconstructs the exact original diff and checks standalone
apply/reverse identities. In its ignored source image, the original21 controls
pass and the expanded32 produce the intended20 assertion failures and one
literal-module error. The wrapper returns success only after validating these
actual native outcomes. Production sources are not changed. This Python replay
adds no product, database or runtime admission qualification.

### Administering a node's inbox

```text
POST /v1/nodes/quarantine     mark one command so it is never re-delivered
POST /v1/nodes/replay         reverse a quarantine and re-sequence to the tail
POST /v1/nodes/inbox/prune    delete finished rows older than a window
GET  /v1/nodes/inbox          inspect the inbox
```

Three operator verbs act on one node's durable inbox: **quarantine** marks one
command so it is never re-delivered, **replay** reverses that quarantine and
re-sequences the command to the tail, and **prune** deletes finished rows older
than a window. Each now runs one transaction under the tenant's **shared**
authority guard, holding the admission, a tenant-bound row selection, the
mutation and the final effect record.

**The repair here is a cross-tenant one.** `node_inbox` has carried a `tenant_id`
column since the migration that created it, and none of the three verbs used it.
Measured against the superseded routes, with an administrator of tenant A acting
on a node whose inbox rows belong to tenant B:

| Verb | Answer before the repair |
| --- | --- |
| Quarantine a foreign row | `200` — the row was quarantined |
| Replay a foreign row | `200` — the row was un-quarantined and re-sequenced |
| Prune a foreign inbox | `200 {"deleted":2,"before":2,"after":0}` — **both of the other tenant's rows were destroyed** |

Every selection is now bound to the admitted tenant, so a foreign target is
indistinguishable from an absent one and mutates nothing. A foreign prune reports
`deleted: 0` with `before: 0`, because the counts describe the inbox the caller is
allowed to see rather than every row the node happens to hold.

The guard is shared: none of the three writes authority or advances the
revocation epoch, so none needs to fence other operations. What they need is to be
fenced BY a revocation, which the shared mode provides. Exactness against another
administrator comes from a row lock, at the granularity that actually conflicts.

⚠️ **The fourth verb, and why it was late.** `GET /v1/nodes/inbox` — the
inspection — is not a mutation, and the census behind the repair above scoped
itself to the node administrative *mutations*. It was correct about its own scope
and silent about the read, which therefore kept selecting by node id alone until
`SIGNOFF-REPAIR.3.5.3`. Measured against that superseded route, an administrator
of tenant A naming its OWN tenant and tenant B's node received both of B's rows
in full — command ids, thread ids, delivery state and payloads.

⭐ The general shape is worth carrying: **the caller supplies two independent
identifiers, and the handler checked one of them.** The admission proves you
administer the tenant you *named*; nothing tied that tenant to the node. Compare
`GET /v1/calls/{call_id}`, which loads the call first and authorizes against the
call's OWN tenant — there the tenant is derived from the target, so the two
cannot disagree. The inspection keeps its caller-supplied tenant (removing a
required parameter is a wire change on a public route) and now carries it into
the select, so a node outside your tenant returns an empty row list rather than a
refusal. It takes no transaction and no guard, deliberately: a read has no
check-then-act, so an older snapshot cannot produce an unauthorized effect.

| Request | Result |
| --- | --- |
| Quarantine a live command | 200; the effect records `applied` with the submitted reason. |
| Quarantine a command that is already quarantined | 409; the effect records `no_op`. |
| Replay a dead-lettered command | 200; the quarantine is reversed and the effect records `applied`. |
| Replay a command that is not dead-lettered | 409; the effect records `refused`/`invalid_transition`. |
| Replay with `allow_possible_duplicate: true` and a reason, for a command the node dead-lettered as `retry_requires_authorization` | 200 with a fresh `command_id` and `reservation_id`; the parent stays quarantined and the effect records `applied` under `node_command_replay_possible_duplicate`, with the reason. |
| Either replay mode on a superseded parent | 409 `invalid_transition`; follow the new command id from the original retry response. |
| The same for any other command | 409; the effect records `refused`/`invalid_transition`. |
| The same when the thread's ceiling has no room | 409 `budget_unavailable`; the denial is also recorded in the budget ledger. |
| Prune, with rows old enough | 200 with the measured `before`/`deleted`/`after`; the effect records `applied`. |
| Prune, with nothing old enough | 200 with the same measured receipt and `deleted: 0`; the effect records `no_op`. |
| Any verb naming a command or node outside the caller's tenant | The same answer an absent one gets, and nothing changes. |

#### Replaying with the possible-duplicate authorization

A node that loses a provider's response cannot know whether the provider ran,
so it records `outcome_unknown` and will not run the work again on its own. On
its next tick it dead-letters the work item with the reason
`retry_requires_authorization` (§9.8). The tenant's administrator can then
authorize the re-run, accepting that the provider may be charged twice. This
is §11.3's *explicit possible-duplicate budget/side-effect authorization*,
and the only retry of an unknown outcome §14.6 allows (`SIGNOFF-REPAIR.4.4.7.2`):

```text
POST /v1/nodes/replay
{ "tenant_id": "ten_…", "node_id": "rol_…", "command_id": "work_evt_…",
  "allow_possible_duplicate": true,
  "reason": "the provider's own records show no charge for the lost call" }

200 { "node_id": "rol_…", "command_id": "work_retry_…",
      "replayed_at": "…", "reservation_id": "res_…" }
```

What happens in that one transaction:

- It applies only to a command dead-lettered for exactly that reason; the
  authorization attaches to nothing else. A reason is required, and the audit
  records the operation under its own kind, so it can never be mistaken for a
  plain replay.
- A **fresh reservation** pays for the possible duplicate, on the same path a
  dispatch uses. The original reservation stays held, because the lost attempt
  may have consumed it. If the thread's ceiling has no room, the re-run is
  refused with `budget_unavailable`. The original is held past its ten-minute
  window, because its attempt's outcome is unknown (`SIGNOFF-REPAIR.4.5.1`, the
  budget chapter).
- The retry is a **new command** carrying `allow_possible_duplicate: true` and
  its fresh reservation. Follow the response's `command_id`, not the id submitted
  in the request. It has a new cursor and local operation; the parent remains
  quarantined with its original payload and reservation. Replaying that parent
  again, with either replay mode, returns `409`. If the retry itself later needs
  authorization, submit its new id. The server keeps its original logical root.
- Results still name the physical command they actually ran. Each settles only
  that command's reservation, even if an older result arrives late. A separate
  server-owned idempotency claim chooses one logical outcome across the family.
  A second physical answer gets `invalid_transition` in its event receipt and
  still settles its own usage: another provider attempt is spend even when its
  answer cannot become another contribution. Unknown counts retain the reserved
  charge. Re-emitting one physical result remains idempotent.

For example, if `work_evt_A` used `res_A` and its authorized retry is
`work_retry_B` using `res_B`, a late report naming A settles A. A report naming B
settles B. Whichever first reaches the logical outcome gate determines the
work's answer or domain refusal; the other cannot take its physical result slot
or add a second contribution. This identity rule adds no work-report fields and
continues to ignore a node-supplied `reservation_id`.

R0770 implements this prospectively. Its small Rust syntax/format check passes;
new old/new receipt-order and current replay/replacement assertions are authored
but unexecuted. Native races, migration/rollback and frozen/current-node checks
remain in the later verification batch. Earlier in-place replays may already
have overwritten their old binding; they are not automatically reconstructed or
qualified by this migration. Historical reconciliation has its own owner. The
node-channel grammar and SDK1 shapes remain, but an older server binary does
not implement this new logical-outcome rule. Details:
`docs/decisions/2026-10-26_retry-commands-keep-their-own-reservations.md`.

**Wire changes.** The quarantine reason was already required; it now also has to
be at most 1 024 UTF-8 bytes and free of control characters, and it is persisted
with the effect as well as on the row. The first quarantine returns
`quarantined_at` with microsecond precision and an explicit UTC offset
(`+00:00`). It shares the guarded database sample with its admission and effect.
A repeat returns `409 invalid_transition` naming the original stored date. The
repeat's no-op effect uses its own evaluation instant. An unreadable original
date returns `500 dependency_unavailable` and rolls back that admission.
Ordinary replay also refuses an unreadable stored quarantine date with the
same storage error. Both replay modes share one guarded database time across
the new inbox decision, the admission, the effect and `replayed_at`. Prune
subtracts the requested age from its own guarded evaluation instant and uses
the resulting `cutoff_at` for all three retention classes. Successful replay
and prune replies preserve PostgreSQL microseconds and the `+00:00` offset.
Every confirmed admitted outcome carries the
`x-reasonbraid-authorization` receipt. A refusal before admission or an
unconfirmed commit does not invent that header. One message
is retired: a replay that lost a concurrent race used to say so, and the row lock
now makes that state indistinguishable from any other command that is not
dead-lettered, so it receives that same typed answer instead of a claim about a
race the lock no longer permits.

The retention rule is unchanged: prune never deletes a **quarantined** row, so an
age-based sweep cannot destroy quarantine evidence.

**Prune removes three classes of row, and its receipt names them separately.**
Rows the node acknowledged holding are aged by that acknowledgement. Rows
without an acknowledgement whose admitting grant is still marked active but
has passed its expiry — §10.6's `expired` — are aged by that expiry. The window
measures time since the grant expired, independently of whether the row had
previously been offered. The response carries `deleted_delivered` for the
acknowledged class, and `deleted_expired` and `deleted_revoked` beside the total
for the two unacknowledged classes. These fields describe stored receipts and
authority clocks; they do not prove provider execution.

Unacknowledged rows whose admitting grant was **revoked** are the third class,
aged by the instant of the revocation itself. `migrations/0077`
gave the grant that instant: the status change and the effect record are stamped
with the same database time, sampled once after the guard wait, so the row and
the audit trail agree by construction rather than by two clocks matching.

⛔ **`revoked_at` answers *when* and never *whether*.** `status` remains the sole
answer to whether authority stands, so the liveness predicate and the delivery
view are untouched by that column. A NULL on a revoked row means the instant is
**not recoverable** — a revocation applied before `migrations/0058` created the
audit record the backfill derives from — never that the row is live. Such a row
keeps the retention every revoked row had before: there is no clock to age it by.

**The backfill is driven by a control, not only applied by one.** Every
PostgreSQL suite applies `migrations/0077`, so its SQL has always parsed — but a
join that matched *nothing* would have looked exactly like one that matched
correctly. The upgrade suite now seeds an already-revoked grant and boundary
with their effect records and asserts the migration dates each one to the
effect's own instant, alongside five rows that must stay NULL: no effect record
at all, a `no_op` (a repeated revocation, whose instant belongs to the first),
a `refused`, an `applied` effect recorded under a *different tenant*, and a row
that is not revoked. Six deliberate mutations of the migration each turn that
control red. Two of its predicates cannot be turned red by any upgrade and are
documented as such rather than left looking untested: the `operation->>'kind'`
check, which for every record the encoder can produce is already implied by the
id field the record carries, and the `revoked_at IS NULL` check, which guards a
second run the migration ledger does not permit.

Which decision facts a replay refreshes is deliberately not changed here — that
remains `SIGNOFF-REPAIR.3.4`. Only the transaction they are refreshed in, the
tenant binding, and the clock they read have moved.

### Acting on behalf of someone else

A command envelope may carry an `authority_context`: the actor keeps its own
identity, and names a **subject** whose grant is the authority source, with the
scope it is claiming. §16.3's invariants bound it, and four gates enforce them —
all four, on every delegated request:

| Gate | What it refuses |
| --- | --- |
| the actor's own authority | an actor whose own grant does not cover this action **and this target**. The caller is evaluated against the same target as the subject, so a delegation reaches nothing the actor could not reach alone. |
| the subject's authority | a subject whose grant does not cover the action or target |
| the widening invariant | a claimed scope wider than the subject's grant, or narrower than the request's own target. A delegated request always carries a scope — the subject and the scope are one value, so there is no request shape in which this gate is skipped and the subject's full grant selector applies instead (`SIGNOFF-REPAIR.3.4.1.1`). |
| participation | an actor who is not a participant of the thread — **naming a well-placed subject does not launder an outsider in**, and the refusal names the actor, not the subject |

The audit record names the **subject** as the authority source, and the actor as
the actor; forwarding preserves both.

#### The subject is not asked, and that is deliberate

**A delegation here is trusted impersonation inside one tenant.** The subject
does not consent to it and cannot refuse it; its grant supplies the authority and
the audit names it alongside the actor.

Consent was never a delegation requirement in this project, which is worth saying
plainly because the word appears elsewhere and means something else. The
roadmap's consent is §4.4's — an *enrollment* act, carried on the enrollment
authority boundary as a disclosure shown to the target owner before enrollment
completes. §16.3, where the delegation invariants live, states six of them and
subject consent is not among them.

Because the four gates above hold, **a delegation reaches nothing the actor could
not reach alone**. What the subject loses is not access but narrative: an
authorization record — which §16.9 treats as high-impact evidence — names it as
the authority behind an act it never agreed to. That cost is accepted rather than
dismissed, and the reasoning is recorded in ADR-009: a subject cannot express
consent without something to issue and something to verify, which is the
capability-token option that ADR subtracted, wearing a different name.

It is revisited if a delegation can ever cross a tenant boundary, if a subject
need not be an enrolled principal of the same tenant, or if any of the four gates
is relaxed — each of which fails a named control rather than needing a judgement.

#### The idempotency key is bound to the authority context and the target

A command's idempotency hash covers the operation, the actor, the request body,
**the authority context when the request carries one** (`SIGNOFF-REPAIR.3.4.2`)
and **the target the command acts on** (`SIGNOFF-REPAIR.3.4.6`). It has to,
because the idempotency claim is made *before* authorization and a replay
returns the stored result without evaluating anything:

| | Superseded hash | Now |
| --- | --- | --- |
| same key and body, delegating to a **revoked** subject | `200 replayed=true`, `ok: true` | `409 idempotency_mismatch` |
| authorization records written by that second request | **zero** | — |
| genuine replay: same key, body and subject | the original result | unchanged |

An unauthorized delegation was being told it had succeeded, with nothing in the
audit showing it was ever attempted. `authority_context` is a sibling of `body`
in the envelope, so hashing the body alone could not see it.

⚠️ The hash is a **stored** value, so changing its inputs is a wire change. A
request with no authority context hashes exactly as before — the delegated suffix
is appended only when there is one — so every historical undelegated key keeps
replaying. A historical *delegated* key now conflicts instead of replaying, which
is the safe direction: it refuses rather than returning a result decided under a
different authority.

The **target** half closed a second way for a replay to answer the wrong
question. A thread command's thread arrives as a path segment and no typed body
carries it, while `idempotency` is keyed on `(tenant_id, idempotency_key)` — a
*tenant-wide* key. So the same actor, body and key against a **different thread
in the same tenant** hashed identically, and the second request replayed the
first thread's stored result without thread two ever being looked at:

| | Superseded hash | Now |
| --- | --- | --- |
| same actor, body and key, against a **different thread** | `200 replayed=true`, carrying thread **one**'s `thread_id` and `event_id` | `409 idempotency_mismatch` |
| genuine replay: same actor, body, key and thread | the original result | unchanged |

The target is bound exactly where a caller can vary it independently of the key —
the eleven operations of `POST /v1/threads/{thread_id}/commands`. Three other
callers pass no target and each has its own structural reason: a **creation** has
no thread yet and its target is the tenant, which is already the first column of
the idempotency primary key; the **MCP respond tool** derives its key as
`mcp_respond_{thread}_{hash}`, so the thread is fixed inside the key; and a
**node result** is keyed by the server-assigned `command_id`, which belongs to
exactly one thread. Their historical keys therefore hash byte-identically and
keep replaying.

#### What `delegable` and `max_delegation_depth` do not do

`AuthorityGrant.delegable` and `EnrollmentAuthorityBoundary.max_delegation_depth`
describe a different mechanism: **grant chains** — issuing a further grant *from*
an existing one. Nothing issues such a grant. Every grant's parent is an
enrollment boundary, never another grant, so the machinery has no producer and
there is no depth to bound. The flag is read in exactly one place, at issuance,
to refuse a grant that claims to be delegable under a boundary that is not.

⚠️ They do **not** gate the on-behalf-of path above, and the names invite the
opposite reading. Every dev-profile grant is issued `delegable: false`, under a
boundary that is `delegable: false` with `max_delegation_depth: 0` — so if the
flag gated that path, delegation could never have worked at all. Two controls pin
this, so a reader who notices `evaluate()` never consulting `delegable` finds the
answer rather than re-deriving a wrong one. `SIGNOFF-REPAIR.3.4`'s own census
recorded it as a defect before `.3.4.1` measured what the flag is for.

⛔ One thing is genuinely not required: the subject's **consent** to this
particular actor. Its consequence is bounded to attribution — the actor must
already hold a covering grant and already be a participant, so it gains no reach,
only the audit naming the subject alongside it. Chains, and the depth bound that
would come with them, are a later phase.

### Reading the cross-domain receipt trail

`GET /v1/audit/receipts?tenant_id=…` returns the tenant's cross-domain receipts:
the local record of every interaction that crossed into another tenant's domain.
Accepting a federation direction writes one in the same commit as the
acceptance, which is what makes the trail complete rather than best-effort.

⛔ **This read is `tenant_admin`-gated**, not merely enrollment-gated. It takes the
tenant explicitly as `tenant_id` and the caller must hold tenant administration
over *that* tenant — it is the read carve-out's surface, and it is read-only.

```bash
curl -s "localhost:4310/v1/audit/receipts?tenant_id=ten_0192…" \
  -H 'x-reasonbraid-principal: hpr_0192…'
```

```json
{
  "tenant_id": "ten_0192…",
  "receipts": [
    {
      "receipt_id": "xrec_7c1e…",
      "tenant_id": "ten_0192…",
      "remote_tenant_id": "ten_0193…",
      "kind": "agreement",
      "remote_ref": "sha256:cc4ce56e…",
      "local_ref": "fed_ten_0192…_ten_0193…",
      "created_at": "2026-09-21T10:14:02Z"
    }
  ]
}
```

The kinds are `agreement`, `card_import`, `origin_delivery` and
`origin_execution`. `remote_ref` names the record in the OTHER domain; `local_ref`
the local record it attached to:

| kind | written when | `remote_ref` | `local_ref` |
| --- | --- | --- | --- |
| `agreement` | a direction is accepted | the counterparty's terms digest as read at acceptance (`SIGNOFF-REPAIR.5.3.1`) | the direction's id |
| `card_import` | a card is imported | the digest of the card that landed | the imported role |
| `origin_delivery` | the importing tenant's side, when an origin node **acknowledges** work of an [origin-bound identity](profiles.md#where-an-imported-identity-runs) | the acknowledgement, `ack:{node}:{cursor}` | the work item's command id |
| `origin_execution` | the origin tenant's side, at the same acknowledgement | the importing tenant's authorization record the work runs under | the node's inbox position, `{node}:{cursor}` |

The two delivery receipts are written in the acknowledgement's own transaction
and only on the **first** acknowledgement of a row, so re-acknowledging never
duplicates them (`SIGNOFF-REPAIR.5.3.5.3.3`). They are written only for a row of
another tenant than the node's own that carries an admission: a node's own
tenant's work, and plain channel traffic, cross no mandate and leave none. ⚠️ Until that repair the acceptance's `remote_ref` was
the counterparty's tenant id, and this example showed a kind and an id shape the
code never wrote.

Receipts are returned oldest first, by `created_at`, and the query is bound to
the named tenant — a receipt is a **local** row naming a remote reference, so
this returns what this deployment recorded, never the counterparty's own trail.

The reader validates stored dates against the supported UTC calendar and
preserves PostgreSQL's microsecond precision, for example
`1999-12-31T23:59:59.999999Z`. A stored date outside that calendar yields
HTTP 500 with code `dependency_unavailable` for the whole listing.

### Administering a federation direction

A federation agreement is **both-sides**: each tenant records its own direction
row, and the agreement is EFFECTIVE only when both are `accepted` and both carry
the capability in question. A one-sided proposal widens nothing, and a revoked
direction falls back to the network view.

```text
POST /v1/federation-agreements           propose a direction, or change its terms
POST /v1/federation-agreements/accept    accept a proposed direction
POST /v1/federation-agreements/revoke    revoke a live direction
```

A proposal names `tenant_id` (the proposer's own), `remote_tenant_id`, the two
capabilities `directory_visibility` and `recruitment` (both default `false`),
and optionally `expires_at` — the direction's **lifetime**
(`SIGNOFF-REPAIR.5.3.4`). The proposal accepts a timestamp with a UTC offset and
stores it at PostgreSQL's microsecond precision. An absent expiry gives the
direction an unbounded lifetime. A lapsed direction cannot widen visibility,
permit a card import, or supply live counterparty terms. An expiry at or before
the server's pre-admission clock receives `400 invalid_command`. A malformed
timestamp string receives `422 invalid_command` during body decoding. A lifetime
is not a term — it does not enter the terms digest, since what is permitted is
unchanged by when it ends — but moving it is a change to the direction, so a
re-proposal that moves it resets the row to `proposed` like any other change.

The three verbs each run ONE transaction under the LOCAL tenant's **exclusive** authority guard
(`SIGNOFF-REPAIR.3.3.4.12`), holding the admission, the direction mutation, the
acceptance's cross-domain receipt and the final effect record together. Before
this, each admitted through a shared-guard transaction that had already
committed and then mutated on the connection pool, with nothing recording what
the request did.

**One application-state tenant, with caller coordination.** Each verb writes only the local tenant's own row —
the pairing is both-sides precisely so that neither side mutates the other's —
and the acceptance's receipt is a local row naming a remote reference. A proposal
additionally reads `tenants` to check its counterparty exists, which is the
minimal foreign-ID existence probe the guard contract permits.

All three verbs also retain each distinct acting role's enrollment and retirement
tenant in Shared mode through commit. The target stays Exclusive when scopes
overlap. Humans acquire the target directly; roles first discover only minimal
coordination IDs, then acquire the complete sorted set and reload the caller's
binding and retirement before admission. Discovery and final work share one
fifteen-second operation budget. A retired caller receives the existing
`403 unauthorized`; a changed binding receives `409 invalid_transition` and must
inspect the target before retrying. Both occur before admission and carry no
`x-reasonbraid-authorization` receipt. Ordinary admitted denials and outcomes
keep their existing receipt/effect contract below.

For example, a role enrolled in tenant A may administer tenant B's direction
toward C using a grant from B. The final guards are B Exclusive and A Shared;
C is not presumed to be the caller. If that role's retirement scope is a distinct
tenant D, D is retained Shared too. If B and A are the same tenant, B's Exclusive
mode covers both purposes. A caller's retirement while the request waits is
checked before the direction can change.

This caller-coordination implementation has passed the fast Rust syntax/format
smoke check. Type checking and live propose/accept/revoke interleavings remain
scheduled for the later verification batch. Counterparty expiry now uses the
terms lookup's statement time as described below; native clock qualification
remains separate. An acceptance alone does not establish an effective agreement.

**Why exclusive.** Not because a direction is a revocation in the epoch sense —
none of these advances the tenant's revocation epoch. It is the other reason: all
three are a classify-then-write over a row that **may not exist**, deciding
`applied` against `no_op` or a refusal from how many rows their statement
touched, and a row lock cannot cover an absent row. Under `READ COMMITTED` a
concurrent proposal can insert the direction between another verb's look and its
write.

The wire is unchanged, and three answers that were previously indistinguishable
are now distinguished in the record:

| Request | Answer (unchanged) | What the record says |
| --- | --- | --- |
| propose a new direction, or change its terms | `200 {"agreement_id":…,"status":"proposed"}` | `applied` |
| re-propose on **identical** terms | the same `200` | `no_op` — nothing changed |
| accept a proposed direction | `200 {"status":"accepted"}` | `applied`, with the cross-domain receipt in the same commit — its `remote_ref` the counterparty's terms digest |
| accept one **already accepted** | `409 invalid_transition` | `no_op` — already satisfied |
| accept one **never proposed**, or revoked | the same `409` | `refused` / `invalid_transition` |
| accept while the **counterparty has no live direction** toward this tenant | `409 invalid_transition` naming the counterparty (`SIGNOFF-REPAIR.5.3.1`) | `refused` / `invalid_transition` |
| revoke a live direction | `200 {"revoked":1}` | `applied` |
| revoke one already revoked or never recorded | `200 {"revoked":0}` | `no_op` |

One refusal is **new**, and it replaces a `500`.
`federation_agreements.remote_tenant_id` references `tenants`, so proposing to a
tenant that does not exist used to raise a foreign-key violation — which, once
the transaction carries the admission and the effect record, would make the
refusal unrecordable. The counterparty is now checked before the insert and the
answer is `404 not_found`, recorded. A proposal has to name a real counterparty,
so distinguishing a real tenant from an absent one is intrinsic to the operation
rather than an incidental disclosure; tenant ids are unguessable, so it is an
existence check on an id the caller already holds.

`accepted_at` uses the same checked PostgreSQL instant as the acceptance's
admission and effect. The transaction samples it after the authority guard
wait. The **counterparty expiry check uses the terms query's own
`statement_timestamp()`**, after any guard or admission waits. PostgreSQL
`now()` is transaction BEGIN time and could still consider a counterpart live
after it expired during a wait; reusing the earlier authority time would also
miss an expiry during an admission wait.

For example, if the counterparty expires while acceptance waits for a guard or
its admission record, the later terms lookup finds no live counterpart. A local
`proposed` direction receives the existing `409 invalid_transition`, with its
refusal effect, without becoming accepted or gaining a cross-domain receipt.
Null expiry remains unbounded; expiry exactly at the lookup instant is already
expired. Already-accepted/no-proposal precedence and successful digest/receipt
shapes remain unchanged. The small syntax/format check passes; actual native
guard/admission-wait expiry controls remain in the later batch under11.2.

**What this fences, including the other side.** A card import declares BOTH
tenants in one predeclared sorted set (`SIGNOFF-REPAIR.3.3.4.12.1`): the
importing tenant exclusive, because it issues a grant, and the origin tenant
shared, because it reads the origin's agreement row. Since each direction verb
takes its own tenant's key exclusively, an import is now fenced by a revocation
from **either** side.

The set is declared to the runner, which sorts it, and that is what prevents lock
inversion — two single acquisitions could not, and the guard API deliberately
offers no later upgrade. An origin id that does not parse as a tenant id declares
no second key: there is no such tenant, so there is no state to order against,
and the allowlist rung refuses inside the transaction exactly as it always has.

⛔ Re-proposing with **different** terms resets an accepted direction to
`proposed` and clears its acceptance. That is preserved exactly as it was — it is
how terms are changed — but it means a direction can stop being effective without
anyone calling revoke. What the effective-agreement consumers are guaranteed
across such a change: each side's row is its own declaration and the effective
agreement is the intersection of the two accepted declarations, so a re-proposal
can never widen beyond what the counterparty itself declared
(`docs/decisions/2026-09-23_the-federation-goal-line-two-items-met-two-live-defects-and-the-calls-remote-form-unbuilt.md`).

**Terms have a digest, and an acceptance pins the counterparty's**
(`SIGNOFF-REPAIR.5.3.1`). Every direction row carries `terms_digest`, computed by
the server over the canonical terms — the pair and the two flags — on every
proposal, and backfilled for rows that predate it by the same recipe. Accepting
reads the counterparty's live direction toward this tenant and records its
digest twice: as the cross-domain receipt's `remote_ref`, which is what that
column has always promised, and as `accepted_against` on the accepting row. So
the trail says which terms each side saw when it consented, and a re-proposal
that changes one side's terms changes that side's digest and clears its own
acceptance, while the counterparty's row keeps naming the digest it consented
against. One consequence is on the wire: an acceptance with **no live
counterparty direction** to pin is refused (`409`, naming the counterparty),
which the refusal message had claimed since the verb existed and the code had
never required.

### Importing a portable agent card

`POST /v1/profiles/cards/import` runs the ADR-027 ladder over a card and, if
every rung passes, creates a fresh LOCAL role under the importing tenant's own
boundary. The card's self-asserted capabilities never confer authority — the
local grant is the only authority that acts, which is the ADR-026 invariant.

It runs ONE transaction under the importing tenant's **exclusive** authority
guard (`SIGNOFF-REPAIR.3.3.4.11.3`), and the mode is derived rather than chosen:
the import **issues a grant**, and authority issuance takes the exclusive guard,
so a shared acquisition could not create the grant at all. The origin's Shared
scope and each distinct acting-role enrollment/retirement scope are retained
alongside it. A role's minimal routing read precedes the final transaction;
binding and retirement are rechecked under the complete guard set before
admission. The card's origin is not assumed to be the caller's tenant. Existing
stronger target guards remain Exclusive when scopes overlap.

Routing and import share the existing fifteen-second operation budget. Calling-
role retirement and binding changes use the same pre-admission403/409 responses
as attestation, without an authorization receipt. The digest ladder, consent,
local grant-issuer limitation, provisioning, replay and final effect retain
their existing behaviour. The focused PostgreSQL checks exercise the original
import's timestamps through the full profile read and rollback on a profile
write failure.

Everything admitted remains inside the final transaction, in this order:

| Step | What it does |
| --- | --- |
| Admission | `tenant_admin` for the importing tenant, evaluated on the transaction's own connection at database time sampled after the guard wait. |
| Digest and compatibility rungs | Pure. The digest must re-derive from the card's own canonical bytes, and the schema version must be the supported one. |
| Allowlist rung | The EFFECTIVE recruitment agreement with the origin — both sides accepted, both carrying `recruitment`, and neither expired at the start of this read, after the tenant-guard waits. |
| Boundary | The importing tenant's active enrollment boundary, read in the same transaction that then issues against it. |
| Replay key | The importing tenant's provenance record for this origin role (`SIGNOFF-REPAIR.5.3.2`): one on file answers the original local role and writes nothing. |
| Origin node | Only for `"execution": "origin"` (`SIGNOFF-REPAIR.5.3.5.3.1.1`): the node of the origin role's latest incarnation, enrolled in the origin tenant, read under the origin's shared guard. None refuses `400`, recorded like every rung; the node found is written to the provenance record as `executes_on`. |
| Grant, identity, quota, enrollment, provenance, receipt | The default local grant — issued by the administrator whose admission the import runs under (`SIGNOFF-REPAIR.5.3.3`) — the `agent_roles` row, the per-principal quota row, the enrollment row, the provenance record and the cross-domain receipt. |
| **Profile** | The card's profile, written as the local role's first version. |
| Effect record | `profile_card_import`, with the outcome. |

🔴 The last two lines are the repair. The superseded route committed everything
above the profile and then wrote the profile **on the connection pool**:

| | Superseded route | Now |
| --- | --- | --- |
| A profile write that fails | `500`, with the role, its grant, its quota row, its enrollment and its receipt already durable | `500`, and nothing was written |
| What the directory then held | an identity with no profile to describe it | — |

The boundary and the agreement were read outside the transaction that used them
too, so a boundary revoked in between produced a grant checked against authority
that had already ended.

⭐ **What moving the agreement read inside buys, and what closed the rest.**
Both agreement directions are read in one statement snapshot, and dependent
writes commit atomically in the caller's transaction. Its `READ COMMITTED`
isolation can see newer commits on later statements; it does not hold one
transaction-wide snapshot. The tenant guards provide the ordering against
agreement changes (`PEER-COLLAB.4.3.2.2.2.3.7`). When `.3.3.4.11.3` landed,
the direction verbs took no tenant authority guard, so the transaction alone
could not fence a concurrent agreement revocation. `SIGNOFF-REPAIR.3.3.4.12` then put each
verb under its own tenant's exclusive guard, and `.3.3.4.12.1` made this import
declare both tenants' keys in one sorted set — so the import **is** now fenced by
a revocation from either side, as [administering a federation
direction](#administering-a-federation-direction) describes.

⛔ That paragraph said the opposite for two leaves after it stopped being true,
and so did the same sentence in two source files. Both sentences were accurate
when written and neither was revisited by the repairs that falsified them; the
correction is `SIGNOFF-REPAIR.3.3.4.12.2`, which also deleted the three
superseded services the sentence named. It is recorded rather than quietly fixed
because nothing mechanical could have caught it: each sentence was well-formed,
and only their conjunction was wrong.

**Who issued the local grant.** Its `issuer` is the administrator the import was
admitted under — the human named in the `x-reasonbraid-authorization` receipt's
record (`SIGNOFF-REPAIR.5.3.3`). Until that repair the import minted a fresh
human id as the issuer, an id that named no enrolled principal, the way enrollment
still does for a role's dev grant; enrollment has no admitting principal to name
(it is un-admitted by design until the first non-loopback deployment), while an
import does. A tenant administered by a role rather than a person keeps the
enrollment limitation, and the source says so beside it.

The effect record's target is the digest the server **re-derives** from the
submitted card, not the one the caller presented. On every path but one they are
the same string; when the digest rung refuses, the presented value is by
definition not a digest of that card, while the re-derived one still names the
card the request actually carried.

The allowlist rung is the reason the refusal vocabulary has four codes rather
than three: it refuses a caller who *was* admitted, answering `403` with body
code `unauthorized`, and the record says the same word.

The wire is unchanged — every status, body code and message, including the
grant-refusal message, which is now composed by one renderer shared with the
effect record so the two cannot drift apart. One addition: every answer that
reached an admission carries the `x-reasonbraid-authorization` receipt.

One refusal is **new**, and it replaces a `500`. `agent_roles` carries
`UNIQUE (tenant_id, name)` and `enrollments` carries
`UNIQUE (tenant_id, kind, name)`, while the import writes the card's
`display_label` into both — so a card whose label is already taken in the
importing tenant used to raise a constraint violation and answer
`500 dependency_unavailable`, recording nothing. Re-importing the same card was
the commonest way to reach it; a card from a different origin sharing a label is
another. Both inserts now use `ON CONFLICT … DO NOTHING RETURNING`, so the
collision is a value rather than a raise, and it answers `400 invalid_command`
with an effect record that says the same thing (`SIGNOFF-REPAIR.3.3.4.11.5`).

⛔ That refusal says the **label is taken**, and since `SIGNOFF-REPAIR.5.3.2` it
is only ever a *different* origin's card: a repeat of the same origin role is
decided first, by the importing tenant's provenance record (`card_imports`,
unique per origin role per tenant), and answers a **replay** naming the original
local role with the digest of the card on file — the enrollment route's answer
to a repeat, recorded as a `no_op`. The record is read under the importing
tenant's exclusive guard, which serializes that tenant's imports, so the unique
key is a backstop and never the detector — a raised key would abort the
transaction carrying the admission and the effect record, which is the shape
`docs/knowledge/a-raised-constraint-cannot-be-a-recorded-refusal.md` forbids.
Making the import atomic is also what turned the label collision from a
survivable mess into an unrecordable one: once the admission and the effect record
share the transaction, a raised constraint takes them down with it.

With this, the three unguarded bridges that existed only for this route are
**deleted** rather than left beside their replacements: the unordered grant
creator, the pool-taking boundary loader whose own comment called itself "an
explicit temporary bridge until its complete integration", and the pool-taking
profile writer.

### Attesting a capability claim

`POST /v1/profiles/{role_id}/attest` is the owner's path: §10.1 lets a role
declare its own capabilities, but only as `self_asserted`, and the upgrade to
`owner_attested` rides this audited verb instead. It is gated on `tenant_admin`
for the **role's own** tenant — an administrator of another tenant is denied,
because the admission is evaluated against the tenant the role belongs to, not
the one the caller administers.

It admits and writes in one final transaction under the target tenant's
**shared** authority guard. A calling role also retains its distinct enrollment
and retirement tenant scopes in Shared mode through commit. A preliminary
routing read discovers those IDs; the final transaction rechecks the binding
and retirement after waits, before admission. Routing and the write share the
existing fifteen-second operation budget. A human caller keeps direct target
guard acquisition.

The final transaction samples checked UTC after the authority guard wait.
The admission, profile version and effect record share that instant. The
transaction also holds the role's version anchor `FOR UPDATE` through the
current profile read and the claim upgrade.
A calling role that retired while waiting receives the existing403 response;
a changed binding receives409. Both refusals precede admission and carry no
authorization receipt. The target's missing-profile/claim and admitted outcome
contracts remain unchanged.

The focused PostgreSQL receipt check exercises a successful attestation and
an admitted refusal through this route.

The mode is shared and the reason is measured rather than inherited: an
attestation writes no authority and advances no revocation epoch, so it is not a
revocation in the sense the guard contract means — what it needs is to be fenced
**by** one, which shared mode gives, since a revocation takes the guard
exclusively. Exactness against a concurrent attestation comes from the anchor
lock, at the granularity that actually conflicts.

🔴 What that repaired is not a theoretical window. The superseded route read the
current profile **on the pool** and wrote it back through a different
transaction. Two administrators attesting two different capabilities of one role
each read version N, and each wrote a profile carrying only their own upgrade:

| | Superseded route | Now |
| --- | --- | --- |
| Both callers' status | `200` and `200` | `200` and `200` |
| Claims upgraded in the published profile | **one of the two** | both |
| Error reported to the losing caller | none | — |

Serializing the writes alone would not have fixed it, which is why the read moved
too: the losing writer's version *number* was correct while its *content* was
stale.

The wire is unchanged. The `404` still answers "no profile for this role" and "no
capability by that taxonomy id" with the same message, and the effect record is
where they stop being the same fact — both record `refused` with `not_found`,
alongside the `applied` an upgrade records. One addition: every answer that
reached an admission carries the `x-reasonbraid-authorization` receipt naming it,
which is also the effect record's id. The pre-admission `404` for an unknown role
deliberately carries none — no record exists yet to name.

A repeat attestation of an already-attested claim still writes a new version, as
it always has, and records `applied` rather than `no_op`: a new version row is
protected state changing, so `no_op` would be the wrong claim about it.
