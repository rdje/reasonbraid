# Annex C — How authority is enforced

## In short

How the server makes authority hold under concurrency and failure: the guard each
tenant's transactions take and how long it is held, the order in which a command
checks authority, what the record of an administrative effect adds to the record of
its admission, and how enrollment and the standalone issuance services run inside
one guarded transaction. The rules themselves are in [authority](authority.md).

## Evaluation provenance and historical records

Authorization records now carry an explicit `evaluation` object, including the
existing thread-audit response. Under `SIGNOFF-REPAIR.3.3.3.2.2.1`, final code
passes 51 core units, seven metadata/subject controls, 44 live authority/HTTP/upgrade
tests and strict lint. Final fixed/latest-upgrade controls pass; all results and
shutdown are consumed and the owned cluster removed. Qualification closure
REPAIR-0017 completes implementation 305ed26.

| `evaluation.kind` | Meaning |
| --- | --- |
| `legacy_unspecified` | The producer did not record which evaluation path it used. |
| `boundary_checked` | Ordinary evaluation required an active actual boundary; this includes ordinary reads. |
| `tenant_admin_inspection` | Admission for a named direct own-tenant read using the boundary-status exception, including authority denials. |

For example, new ordinary records contain:

```json
{"evaluation":{"kind":"boundary_checked"}}
```

Historical rows and old writers receive `legacy_unspecified` through migration
0055. Historical core JSON that omits evaluation decodes with that same meaning;
no action is used to guess its prior intent. Newly serialized records include the
field. Older strict readers that reject unknown fields must upgrade before
consuming them. The migration preserves the other historical fields unchanged.

The inspection metadata names the direct human/role principal and inspection,
retaining the selected parent's actual status and grant selector. Source references
remain in the enclosing record. Absent authority sources carry absent references
and absent status/scope evidence. The exact receipt lookup records the requested
typed record ID in its inspection name, separately from its own admission ID.

The metadata for an inspection admission is explicit, for example:

```json
{
  "kind": "tenant_admin_inspection",
  "principal": {"kind": "human", "id": "hpr_00000000-0000-7000-8000-000000000141"},
  "inspection": {"kind": "grants"},
  "boundary_status": "revoked",
  "grant_selector": {"kind": "tenant_wide"}
}
```

This is an evaluation value, not a complete record or a grant. A missing-source
refusal uses null status and selector instead
of borrowing evidence from another tenant boundary or the caller's other grant.

Record readback validates typed IDs, nullable field pairs, decision and target
discriminants, and complete evaluation metadata. Malformed records return a
storage failure; the reader does not guess a denial, drop a subject or panic.
Evaluation, inspection names and shared target selectors require JSON objects.
For example, `{"kind":"tenant_wide","threads":["thr_…"]}` is refused rather than
discarding the named threads; `["tenant_wide"]` is also refused. Canonical
tenant-wide and named-thread selector objects retain their existing shape and
schema. Duplicate and unknown metadata members are errors.
The existing thread-audit view uses the same decoder. Its inventory remains the
existing unpaginated thread view; this change adds no general audit list.

`decided_at` carries the decision instant read back from PostgreSQL, for
example `2026-09-09T00:00:00.123456Z`. The core record uses the shared UTC
representation, and the audit JSON carries an RFC 3339 string. Original mailbox
receipt readback checks exact equality with that stored instant along with the
receipt's record, tenant and role. A current mailbox claim evaluates its own
authority using a fresh database clock.

Evaluation provenance describes admission. It does not prove an effect or that
the entire response reached the caller. The existing policy digest does not bind
this additional field or every source fact. The eight named HTTP reads return
admission receipts, with exact tenant-scoped lookup described below. Ordering and
effect audits remain `.3.3.4`.

## The final administrative effect record

An admission record says a caller **was allowed to ask**. It says nothing about
what the local mutation then did. Collapsing the two would let an operator read
`allowed` as `applied`, so the final effect is a separate, additive record.

`SIGNOFF-REPAIR.3.3.4.7.1` defined the representation and `.7.2` added
durable storage. Grant and boundary revocations became its first producers in
`.8`, followed by spend breaker arm and reset in `.9`.
[Revocation transactions](authority.md#one-transaction-from-the-admission-to-the-evidence)
and [spend breakers](authority.md#arming-and-resetting-a-spend-breaker).

Node effects cover token issuance, certificate revocation, inbox replay,
authorized possible-duplicate replay, quarantine, prune and attempt
adjudication.
[Token issuance](authority.md#issuing-a-node-enrollment-token),
[certificate revocation](authority.md#revoking-a-nodes-certificates) and
[inbox administration](authority.md#administering-a-nodes-inbox).

Profile-card import, capability attestation, federation direction proposal,
acceptance and revocation, and role retirement also record final effects.
[Card import](authority.md#importing-a-portable-agent-card),
[capability attestation](authority.md#attesting-a-capability-claim),
[federation directions](authority.md#administering-a-federation-direction) and
[role retirement](authority.md#retiring-a-role).

Mailbox effects cover policy provisioning, additional Handle-grant issuance
and saved-answer adjudication through their documented operator and prepared
paths. [Mailbox policy](authority.md#private-finite-mailbox-policy-configuration),
[additional Handle grants](authority.md#additional-handle-grants-and-request-receipts)
and [prepared saved-answer adjudication](messages.md#prepared-saved-answer-administrative-effect).

An effect record names four things:

| Part | Meaning |
| --- | --- |
| The admission | The `authz_…` record that permitted this request. It IS the effect's own identifier, so an effect with no admission cannot be represented and there is no second key to keep in step with the first. |
| The operation | One of the administrative mutation kinds above, each carrying its own tenant-bound target. |
| The submitted reason | The caller's reason for an operation that takes one. Operations without a submitted reason carry `null`. |
| The outcome | `applied`, `no_op`, or `refused`. |

The outcome is the fact an admission cannot carry:

| Outcome | What it asserts |
| --- | --- |
| `applied` | The protected target changed. |
| `no_op` | The request was already satisfied — the repeated-revocation shape. No protected state and no revocation epoch changed, and the detail says what was already true. |
| `refused` | A domain rule refused AFTER admission. No protected state and no revocation epoch changed. It carries the exact code the request's own response used — `invalid_command`, `invalid_transition` or `not_found` — so the record and the response cannot disagree about which refusal happened. |

The sixteen operations are the administrative mutations this repair family owns:
grant and boundary revocation; breaker arm and reset; node enrollment-token
issuance, node revocation, inbox command replay, quarantine and prune, an
ambiguous attempt's adjudication, and a replay that may run a command twice;
profile card import and capability-claim attestation; and the three federation
direction verbs. The six that take a reason are the two revocations, node
revocation, quarantine, adjudication and the possibly duplicating replay. They were not chosen by taste — the population was measured first, and the
three other `tenant_admin`-gated mutations (automatic thread creation, recruitment
open and close) are deliberately absent because they are owned elsewhere and this
family cannot certify their gates. Resolver registration was a fourth until
`SIGNOFF-REPAIR.7.1.3.1` made it the `resolver_register` site act.

Every variant names a target the **caller supplied**, so the target exists when
the outcome is `refused` just as it does when the mutation applied. Breaker
administration names no target field at all: its target is the tenant, which the
record already carries.

For example, a repeated grant revocation would record:

```json
{
  "record_id": "authz_00000000-0000-7000-8000-000000000001",
  "tenant_id": "ten_00000000-0000-7000-8000-000000000002",
  "operation": {"kind": "grant_revoke", "grant_id": "grt_hpr_…"},
  "submitted_reason": "role retired",
  "outcome": {"kind": "no_op", "detail": "the grant was already revoked"},
  "effected_at": "2026-09-12T10:30:00Z"
}
```

Decoding is strict, because this is evidence:

- an operation, an outcome and a record must each be a JSON **object** — the
  array and bare-string forms the pinned decoder would otherwise accept are
  refused, as they already are for evaluation provenance;
- unknown, duplicate and missing members are errors, and a target identifier is
  nonblank, at most 256 UTF-8 bytes and free of control characters, while a
  reason has the same shape with a 1 024-byte limit — the bounds the site
  registry already publishes, so an operator meets one rule rather than two;
- a `refused` outcome naming a code outside those three is a decode **failure**,
  not a guessed outcome. This build writes these codes, so a code it cannot name
  means the row did not come from a build it understands;
- `submitted_reason` must be **present**, as `null` when the operation takes no
  reason. This record has no history, so a missing member is malformed evidence
  rather than an absent reason.

Two things this deliberately does not do. It does not relabel anything: the
authorization record's JSON is byte-identical, and an effect is a separate row
rather than a new field on the admission. And it makes no historical claim — an
absent effect record means the outcome was never recorded, never that an
operation succeeded or failed.

### Where the effect is written, and what its absence means

Migration 0058 adds `administrative_effects`, keyed by the admission's own
`authz_…` id. It is additive in the strict sense: no existing table, column or
row changes, nothing is backfilled, and the one index it adds to
`authorization_records` exists only so an effect can reference both an admission
and that admission's tenant in a single foreign key. That composite key is why an
effect **cannot** cite another tenant's admission — a structural bound rather
than a rule the writer is trusted to follow.

The writer runs on the caller's **own** transaction, and both halves of that
matter:

| Property | What provides it |
| --- | --- |
| Evidence and mutation commit together | They are the same transaction, so there is no window in which one exists without the other. |
| An evidence failure rolls the protected write back | Same transaction again: a rejected effect aborts the mutation rather than leaving it unexplained. |
| The whole thing is ordered against an authority change | The caller's tenant authority guard, which it already holds. The writer takes no guard of its own — that would be a second acquisition on a connection that already has one. |

Reading is an **exact own-tenant lookup** by admission id: the tenant filter is
applied before the row is decoded, so a foreign tenant's malformed evidence is
indistinguishable from an absent record and cannot become an existence oracle.
There is no list, no pagination and no query language.

Two failure answers are deliberately different, and an operator acts on them
differently:

- **absent** — no outcome was ever recorded for that admission. Every request
  admitted before this table existed reads that way, and so does every route
  that has not yet been migrated onto the writer. It does **not** mean the
  operation did nothing, and it does not mean the operation succeeded.
- **a storage failure** — the row exists and this build cannot read it. The
  reader never guesses `applied` and never downgrades an outcome it does not
  recognise into one it does.

The database constrains the `kind` discriminant of both JSON columns to the
closed vocabularies above; everything below the discriminant is the codec's to
enforce, which is why a row can pass the column constraint and still be refused
on the way out.

The three refusal codes are their own small vocabulary rather than the §9.8
reason-code registry, and the reason is worth stating because the first attempt
went the other way. Reusing §9.8 looked like exactly the right move — one
registry, no drift. Measuring it said otherwise: the registry publishes 20 codes,
the product emits 19 distinct ones, **10 of which the registry does not contain**,
including the `not_found` that a revocation's 404 returns. So a record typed
against §9.8 could not say what the response said. These are instead what the
administrative handlers actually refuse an admitted operation with, and their
wire names are literally the strings in the response body. The registry's own
reconciliation is tracked separately as `SIGNOFF-REPAIR.11.7`; it is a wider
finding than this chapter.

⚠️ The set was **three** until `SIGNOFF-REPAIR.3.3.4.7.4`, and the correction has
the same shape as the original mistake. That census classified every
`unauthorized` in the fourteen handlers as the admission's own denial — which is
already the authorization record's job and writes no effect — and it was right
thirteen times. The fourteenth is the card import's **allowlist rung**, which
refuses a caller who WAS admitted, because the importing tenant holds no
effective federation agreement with the card's origin: a precondition about the
two tenants, not about the caller's grant. Re-measured across all fourteen
handlers, there is exactly one such site. A denied admission still writes no
effect record at all, so a `refused` outcome carrying `unauthorized` always means
the request was allowed and the operation was not.

## Ordering a thread command against an authority change

A thread command now takes the tenant's authority guard **before** it claims its
idempotency key, locks the aggregate row, or touches quota and inbox state. The
mode is *shared*, so commands still run concurrently with one another; a
revocation takes the *exclusive* mode and therefore fences every command that
has not already passed that point.

This is an ordering that previously did not exist at all, rather than a race
window that has been narrowed. Before it, the command path took no guard, so a
revocation and a command had no defined order between them.

The decision time is now **database** time, sampled after the guard and the
idempotency claim have both waited, rather than the process clock read before
them. A grant that expires while a command is queued is evaluated as expired,
not as it stood when the request arrived. The standalone `authorize` API keeps
its explicit timestamp parameter, so its documented evaluation-time behaviour is
unchanged; only the live effect entrypoints choose their own current time.

| Order | Result |
| --- | --- |
| A revocation holds the exclusive guard when a command arrives | The command waits, then evaluates against the revoked authority. |
| A command holds its shared guard when a revocation arrives | The command commits; the revocation applies to what follows. |
| A grant expires while a command waits | The post-wait database time sees it expired. |
| Two commands in the same tenant | Both hold the shared guard; neither blocks the other. |
| A command in an unrelated tenant | Unaffected — the guard is per tenant. |

Each row is a live control in the `command_ordering` suite rather than a
consequence read off the design: the wait, the shared-mode bound (which covers
both the concurrent-commands row and the unrelated-tenant row), and the
post-wait evaluation of authority that ended underneath a blocked command. The
last of those was argued rather than measured until `SIGNOFF-REPAIR.3.3.4.4.1`
added it, and it is falsified rather than merely green — with the guard
acquisition removed, the command completes before the authority changes at all.

This orders a command against an authority change. It is not a claim about
replay-hash or consent semantics, which remain `SIGNOFF-REPAIR.3.4`, nor about
automatic-initiation preflight, which remains `.5.2`.

## Serializing a profile write, where no authority is being decided

Not every write that needs a transaction needs a **guard**, and the profile
writer is the worked example of the difference (`SIGNOFF-REPAIR.3.3.4.11.1`).

`PUT /v1/profiles/{role_id}` is gated on identity — only the role itself writes
its own profile, the owner's path being the attestation verb — so it evaluates no
grant and produces no authorization record. There is no authority decision for a
tenant guard to order it against, and taking one would block every concurrent
operation in the tenant to buy nothing. It takes no guard, deliberately. The two
admitted routes in the same family, capability attestation and card import, do
take one, because theirs are admissions.

What it does need is **serialization against itself**. Every write is a new
content-addressed version, and the version number is per role, so two concurrent
writers for one role must not choose the same number. `profile_versions` carries
`UNIQUE (role_id, version)`, and leaving that constraint to decide was measured
to be the wrong answer twice over:

- It refuses rather than queues. Two writers read the current version, both add
  one, and the second receives a `500` carrying `duplicate key value violates
  unique constraint`, where it should have received the next version.
- A constraint violation **aborts the transaction**, so once a write has to
  record anything about itself — an admission, an administrative effect — the
  refusal cannot commit alongside the evidence at all.

So the writers serialize at the role's own anchor row in `agent_profiles`, and
the anchor is created **inside** the acquisition rather than before it:

```sql
INSERT INTO agent_profiles (role_id, current_version, updated_at)
VALUES ($1, 0, $2) ON CONFLICT (role_id) DO NOTHING;
SELECT current_version FROM agent_profiles WHERE role_id = $1 FOR UPDATE;
```

The order matters and is not cosmetic: `SELECT … FOR UPDATE` over a row that does
not exist yet matches nothing, locks nothing and returns immediately, so a
lock-only fix would protect every write except a role's **first** — the one case
where the anchor has not been created. This is the same two-step the tenant
authority guards themselves use for first-use acquisition. The `UNIQUE`
constraint stays as the backstop that proves the lock is working; it should
never fire.

One wire-visible value changes and nothing else: `written_at` is now the write
transaction's own database time rather than a process clock read taken before
the anchor wait, so a writer that queued behind another records when it actually
wrote. Status codes, the response fields and the content addressing — identical
content still hashes identically — are unchanged.

## Tenant transaction foundation and remaining integration

The selected contract in `SIGNOFF-REPAIR.3.3.4.1` keeps a shared tenant-authority
guard through an ordinary protected local transaction and an exclusive guard
through authority issuance/revocation. A dedicated full-tenant-key table preserves
the standalone authority API's ability to operate without a tenant identity row.
The guard comes before lease, idempotency and domain locks; live decision time is
sampled after earlier waits. Final administrative effect evidence will remain
distinct from admission, with the mutation and its required evidence in one commit.

Migration 0056 and the private guard owner are implemented under
`SIGNOFF-REPAIR.3.3.4.2`. The isolated tests compile that exact source. Under
`.3.3.4.3.2`, five standalone service paths now use the guard: boundary creation,
grant creation, active-boundary lookup, grant revocation and boundary revocation.
All 85 selected controls (84 live / one pure), focused strict lint and book
checks pass, including both HTTP commit-failure routes. All results/shutdown are
consumed and the three owned clusters are absent.
The source census covers 42 direct named-call locations across 101 tracked Rust
source files, plus transitive HTTP/MCP/node/state-service and authority mutations.
The exact scope and remaining policy owners are recorded in
`docs/tasks/artifacts/signoff_review/tenant-authority-paths.md` and
`docs/decisions/2026-09-09_tenant-authority-transaction-order.md`.

### What is on the shape, and what is not

`SIGNOFF-REPAIR.3.3.4.13` re-derived that census after `.8`–`.12.1` landed, with
instruments rather than a re-reading. The direct named-call surface fell from 42
locations to **27** while the corpus grew from 101 files to 118 — the shape the
integration predicted, since callers stopped naming an authority function
themselves and started entering a guarded service that names it once.

A second instrument produced this historical snapshot of **118 registered
routes**, following lexical delegation to classify admission functions:

| Gate reached | Routes | Of which mutate |
| --- | --- | --- |
| **guarded transaction** | **18** | **18** |
| pool tenant-admin inspection | 9 | 0 |
| pool tenant-admin | 11 | 3 |
| pool authorize | 6 | 1 |
| identity only | 74 | 42 |

At that snapshot, 46 mutating routes did not match guarded admission. Their
named repair owners included policy (`.9.1`),
evaluation and routing (`.8.2`), evidence (`.7.4`), recruitment (`.5.2`),
resolvers and resources (`.7.1`), deployment (`.9.3`), regions (`.3.2`), adapters
(`.10.1`/`.10.2`), workflow (`.8.1`), directory matching (`.5.1`) — and being
owned is not being repaired. This table is historical measurement, not a
current certification of lock order, retained guards or runtime effects.

`REASONBRAID-REPAIR-0724` makes the classifier follow declared private API
children and preserve function namespaces. The current corpus has 140 routes.
Close changes from pool tenant-admin to guarded transaction after its repair.
`GET /v1/evaluations/runs` changes from tenant-admin inspection to identity only:
the old walk credited the unrelated API `list_runs` helper when the handler
actually called `crate::evaluation::list_runs`. This is a measurement correction,
with no production change to that read. Response retains identity-only admission
while separately retaining its complete tenant guards. An admission label alone
therefore cannot establish whether a request holds a guard through its effects.

R0740 corrects another instrument defect: comments, literals and following
items could supply gate names and false graph edges. On the same R0739 source,
all140 route keys and73 declared mutation verbs remain; four read labels and20
other closure counts change. Metrics/backups now classify as pool authorize,
breaker inspection as pool tenant-admin inspection, and resource inspection as
identity only. This repairs the measurement, with no server behavior change.
The118-route table above remains its historical predicate's observation. A
named source revision and a named instrument version are both needed to compare
measurements. The current method and every difference are recorded in
`docs/decisions/2026-10-06_route-gate-labels-require-call-tokens.md`;
[the authority chapter](authority.md#reading-the-route-admission-census) explains
its limits and commands.

R0724's shared-registry write census preserves its historical 43 writer routes
while correcting namespaces. Five macro-generated evaluation wrappers use the
labelled module-reach over-approximation; resolver registration becomes precisely
reachable. R1119 then adds the site-authority Handle-grant audit route. The
current fixed baseline has 44 writer routes, 23 reached by the precise walk,
including 9 identity-only writers across 10 site-global tables, with zero
unadjudicated tables. Neither a site-global schema nor this lexical census alone
establishes a disclosure defect.

The read-reach census retains the same 31 tables and tenant derivations. The
recruitment-offer readers only reorder after relocation; responses gains an
internal call-keyed joiner probe and guarded recheck. These source measurements
add no public disclosure guarantee; hidden-call answers remain owned by `.3.10`.
Both drift gates reconstruct fixed R1130/read and R1119/write epochs from
checked authored Rust/SQL sources using pinned current detectors. Generated TSV
baselines are removed/ignored; the authored scope judgments remain in
`docs/registry_baseline_adjudications.md`. Default missing source refuses.
The reader scan misses runtime-built SQL and does not prove predicate correctness;
its controls check named lexical examples, not the absence of all such queries.

Fixture cleanup retains the persistent `tenant_authority_guards` keys defined
by migration0056. They carry no identity, grant or domain payload and must
survive authority use. This exact retention exception is separate from seeded
reference data; ordinary tables and other coordination-like names still require
an explicit purge plan. The conservative evaluation module-reach also requires
the routing fixture to purge all seven evaluation tables.

The profile route was deliberately excluded from that admission classification:
`PUT /v1/profiles/{role_id}`: it is gated on identity rather than on a grant, so
it produces no authorization record and there is no admission for a guard to
order. Its version write is [serialized](#serializing-a-profile-write-where-no-authority-is-being-decided).
Retirement coordination after a wait is a separate requirement, still owned by
`PEER-COLLAB.4.3.2.2.2.3.15`; identity-only admission does not exempt that check.

No obsolete bypassing executor remains: 84 functions are declared across the
authority modules, 10 are never called, and all 10 are `#[test]` functions the
harness reaches by name.

## Standalone issuance and status services

The four standalone writers hold the tenant's exclusive guard through their
transaction; active-boundary lookup holds a shared guard through its read. The
same full tenant key coordinates issuance with grant/boundary revocation. The
services also retain their target-row locks and exact tenant predicates, so a
foreign target cannot be mutated and an already revoked target does not advance
the epoch. Unknown stored target status now produces safe HTTP 500 with the
original target and epoch preserved, rather than being overwritten as `revoked`.

| Standalone issuance scenario | Behavior |
| --- | --- |
| Parent-boundary revocation obtains the tenant guard first | Issuance waits, then reads the revoked parent and refuses. |
| Issuance obtains the guard first | Revocation waits until issuance finishes, then revokes the attributed parent. |
| The parent expires while issuance waits for the guard | The fresh database-time evaluation refuses the grant. |
| The parent is active but starts tomorrow | Standalone issuance refuses until the parent is live. |
| The parent is live now and the grant starts tomorrow within its window | The scheduled grant remains supported. |
| A grant names a different tenant's parent | Refuse the binding without locking or decoding the foreign policy. |

The time check occurs after guard acquisition and the own-tenant parent lookup,
immediately before INSERT. It does not promise that the parent remains live at
commit acknowledgment or response delivery. Every later use of the grant still
checks the parent and grant validity windows normally.

`create_boundary` now returns `Result<(), AuthorityTransactionError>`. This public,
non-exhaustive error keeps ordinary `Storage(sqlx::Error)`, pre-commit `Deadline`,
and unconfirmed `Commit(sqlx::Error)` / `CommitDeadline` distinct. Storage and
commit errors retain their original SQLx source. Boundary creation inserts a new
row; it does not re-activate or replace an existing boundary.

`GrantCreateError` adds `BoundaryNotLive { boundary_id }` for the new issuance-time
refusal and `Transaction(AuthorityTransactionError)` for guarded transaction
failures. Ordinary storage failures still expose the original SQLx error directly
through `Storage` and `Error::source`; a commit failure preserves its transaction
phase rather than being collapsed into that variant. Code matching the
non-exhaustive enum must continue to handle unrecognized future failures safely.

A standalone grant refusal now aborts its guarded transaction. For example,
`MissingBoundary`, `Refused` and `BoundaryNotLive` insert neither a grant nor a
first-use coordination anchor. An anchor that already existed stays intact. A
deferred constraint on a provisional anchor cannot replace the established
refusal, because this path does not attempt COMMIT. The successful grant path
still commits normally and preserves the commit-error contract below.

The private transaction API supports typed callback errors through the same
bounded guard and connection owner. A returned error aborts preceding work; a
successful callback value commits that value and its local effects. For example,
a recorded authorization denial may deliberately be a successful transaction
value, while an enrollment policy refusal must roll back its provisional rows.
These are explicit choices at each call site. Converting a domain refusal into a
SQL protocol error would lose that distinction. The complete enrollment handler now uses this entrypoint under
`SIGNOFF-REPAIR.3.3.4.3.3.2`. The typed-error
prerequisite passes 89 selected controls (88 live / one pure), focused strict lint
and rendered book checks. All results/shutdown are consumed; both owned clusters
are absent. Evidence is recorded in
`docs/tasks/artifacts/signoff_review/typed-rollback-errors.md`.

HTTP routes using these guarded services return a distinct error if a commit was
attempted but its outcome is unconfirmed:

```json
{"code":"commit_outcome_unconfirmed","message":"transaction outcome is unconfirmed; inspect the target before retrying"}
```

The status is HTTP 500. The response exposes neither SQL details nor a claimed
rollback. Inspect the relevant tenant state before deciding whether another
request is appropriate. This is an additive error-code contract; ordinary
pre-commit storage/decoding failures retain `dependency_unavailable`. A deferred
constraint failure may be shown by a controlled test to have rolled back, while
an acknowledgment timeout can leave a committed row. The public error must
preserve uncertainty across both situations.

Complete development enrollment now retains its exclusive guard through all
local writes, as described below. Card import still uses the separate guarded
active-boundary lookup followed by its existing insertion bridge, which does not
retain that guard or apply the guarded service's time check. Its complete
transaction owner is `.3.3.4.11`. Node-certificate epoch writes retain `.3.3.4.10`.
HTTP revocation admission, submitted reason and final effect are now ONE
transaction under `.3.3.4.8`, described above; the two superseded revocation
services were removed rather than left as a second, unordered path.

## Development enrollment transactions

`POST /v1/enrollments` and `rb enroll` use one exclusive tenant guard from the
replay lookup through commit. New-tenant identity, tenant quotas, boundary, grant,
principal identity, principal quota and enrollment rows commit together. Existing
tenants use their active boundary on the same connection. A typed pre-commit
refusal rolls back every provisional row, including a new coordination anchor;
pre-existing anchors remain intact. Concurrent requests for the same existing
(tenant, kind, name) produce one new principal and a replay of that principal.

A new human request creates a tenant and its development boundary:

```json
{"kind":"human","name":"alice"}
```

The successful response has `replayed: false`, a tenant ID, a human principal ID,
and both `boundary_id` and `grant_id`. Supply that tenant ID when enrolling a role
(the abbreviated IDs below are placeholders for actual response IDs):

```json
{"tenant_id":"ten_…","kind":"role","name":"reviewer"}
```

A new role response includes `grant_id` and omits `boundary_id`. Omitting `actions`
grants `thread_contribute`, `thread_invitation_respond` and `message_send`; a
tenant whose boundary predates `message_send` gets the first two only
([Messages between roles](messages.md#who-may-send)). To request a specific
action set on first enrollment, use for example:

```json
{"tenant_id":"ten_…","kind":"role","name":"observer","actions":["thread_inspect"]}
```

A role that may start threads on its own declares its grant's bounds in the same
body:

```json
{"tenant_id":"ten_…","kind":"role","name":"scout","actions":["thread_create_auto"],
 "spend_limits":{"amount":50.0},
 "auto_bounds":{"topics":["retention","evidence"],"max_depth":2}}
```

A role that creates threads may be held to fewer decision rules than the
charter allows:

```json
{"tenant_id":"ten_…","kind":"role","name":"drafter","actions":["thread_create"],
 "decision_rule_constraints":["owner_decides","advisory_synthesis"]}
```

Repeating the same tenant, kind and name returns the original principal, with
neither a new grant nor a changed action set:

```json
{"tenant_id":"ten_…","principal_id":"rol_…","kind":"role","name":"reviewer","replayed":true}
```

Replay precedes action parsing and authority lookup, so a replay with different
or invalid action names still returns that existing principal. It also remains
available after boundary revocation; it grants no new permission. Unsupported
kind and malformed tenant IDs are rejected before replay. A new role needs an
explicit tenant and active boundary. Missing active authority is checked before
parsing role action names. A new human request without `tenant_id` creates a new
tenant each time; matching names across separate tenants do not imply replay.

| Enrollment scenario | Result |
| --- | --- |
| Enrollment obtains the tenant guard first | Revocation waits until enrollment's complete local transaction finishes. |
| Boundary revocation obtains the guard first | New enrollment waits, then refuses without a new grant or identity. |
| The parent expires while enrollment waits | Fresh database-time evaluation returns 400 `invalid_command`, identifying the non-live parent. |
| The active parent starts in the future | New enrollment refuses until the parent is live. |
| Role actions exceed the current parent ceiling | 400 `invalid_command` retains the structural violation details. |
| Identity, quota, grant or enrollment storage fails before commit | Safe 500 `dependency_unavailable`; provisional local writes roll back. |
| A commit acknowledgment fails or times out | Safe 500 `commit_outcome_unconfirmed`; inspect state before deciding whether to retry. |
| A standalone boundary exists without a tenant identity | Enrollment fails the identity FK; it cannot silently manufacture a tenant. |

A new bootstrap boundary starts at database time sampled after guard acquisition
and replay lookup. Grant issuance checks its actual parent's live window again
immediately before INSERT, after preceding authority waits. This is an evaluation
instant; the guard does not stop time or guarantee response delivery before
expiry. Commit failures retain uncertainty even when a controlled deferred fault
can prove that its particular transaction rolled back.

For a new bootstrap whose success response is lost or whose commit is
unconfirmed, a caller that omitted the request key may not know the generated
tenant ID. Operator database reconciliation can still be needed. Repeating the
same human name without a tenant ID or request key is intentionally a new request
and can create another tenant. A live control observes HTTP commit uncertainty,
then the original committed bootstrap, then a distinct tenant from a repeated
no-key request. Keyed callers recover through the protocol below, and the CLI is
one: it persists its request key before sending
([bootstrap recovery records](cli-bootstrap-state.md)).

Enrollment remains a development trust mechanism. A human receives the fifteen
explicit dev admin actions (every registered action except `thread_create_auto`;
fourteen in a tenant whose boundary predates `message_send`, which then leaves it
out) regardless of an `actions` field, and its grant names
that human as issuer. A role's grant records a newly generated human issuer handle;
that handle is not authenticated issuer provenance. Caller/issuer policy remains
owned by `.3.5`; enrollment cannot issue site-operator grants. Qualification and
exact rollback/race evidence for this integration are tracked in
`docs/tasks/artifacts/signoff_review/enrollment-transaction.md`.

### Recover one bootstrap with a persisted request ID

`POST /v1/enrollments` accepts an optional `bootstrap_request_id` for a human
creating a new tenant. Generate a fresh RequestId once and **durably persist it
with the exact request and server identity before the first send**. Its wire form
is exactly 40 characters: `req_` followed by a lowercase, hyphenated RFC UUIDv7.
The server continues generating the tenant and principal IDs. This key cannot
select an existing tenant for new authority.
In Rust, EnrollRequest and EnrollResponse carry an optional bootstrap_request_id;
None keeps the unkeyed wire shape.

The following IDs are illustrative; clients must generate their own request ID:

```json
{
  "kind": "human",
  "name": "operator",
  "bootstrap_request_id": "req_00000000-0000-7000-8000-000000000001"
}
```

A successful original response contains the complete creation outcome:

```json
{
  "tenant_id": "ten_00000000-0000-7000-8000-000000000002",
  "principal_id": "hpr_00000000-0000-7000-8000-000000000003",
  "kind": "human",
  "name": "operator",
  "boundary_id": "bnd_ten_00000000-0000-7000-8000-000000000002",
  "grant_id": "grt_hpr_00000000-0000-7000-8000-000000000003",
  "bootstrap_request_id": "req_00000000-0000-7000-8000-000000000001",
  "replayed": false
}
```

Resubmit the same request ID and name to the same authoritative store after a
lost response or `commit_outcome_unconfirmed`. A committed result returns all
these original fields with `replayed: true`. If the original transaction rolled
back, the same key can complete creation once. A concurrent request may still hit
a bounded lock/deadline error; retain the key for subsequent recovery. A new key
means a distinct logical bootstrap, even when the name is identical.

| Request or stored condition | Result |
| --- | --- |
| Same key and exact name | Original tenant, human, boundary and grant IDs; replay creates no authority. |
| Same key with a different name | 409 `idempotency_conflict`; existing binding/outcome remains unchanged. |
| Changed human `actions` list | Ignored by this dev endpoint; same-key/name replay still succeeds. |
| Noncanonical, malformed or non-v7 key | 400 `invalid_command` before database effects. |
| Key combined with a role or a non-null tenant_id | 400 `invalid_command`; keyed recovery is only for new-human bootstrap. |
| Wrong JSON type for the key | JSON extraction refuses with 422; no enrollment effects. |
| Omitted or null key | Existing no-key semantics; no keyed recovery guarantee. |
| Unsupported outcome version, malformed IDs/shape or broken source binding | Safe 500 `dependency_unavailable`; no replacement bootstrap or fabricated result. |
| Revoked or expired original authority | Historical keyed outcome remains recoverable; replay does not reactivate authority. |

Migration 0057 adds an outcome table with a canonical request key, unique tenant
mapping and tenant identity foreign key. It invents no receipts for legacy rows.
The request binding and versioned complete result commit in the same transaction
as all bootstrap rows. Service paths only insert/read these bindings. Database
maintenance, backups and retention must preserve the binding while the original
tenant is recoverable; deleting or reassigning it destroys that recovery guarantee.
Database-owner corruption is refused where detected, not treated as a supported
mutation path or a reason to mint another tenant.

A retry may read only the request-to-tenant route before knowing the original
tenant. It aborts its provisional attempt, then acquires that tenant's exclusive
guard before decoding the full outcome and checking identity/grant/parent
bindings. A concurrent loser likewise rolls back every provisional row and anchor.
At most one redirect shares the original fifteen-second budget; COMMIT errors keep
their unconfirmed phase. Replays validate historical identity bindings without
re-evaluating current grant liveness. This does not add caller authentication or
site-operator credentials.

Server qualification under `SIGNOFF-REPAIR.3.3.4.3.3.3.2` passes 73 selected
controls (72 live / one pure), a final eleven-control fixture rerun and strict
lint. All results/shutdown are consumed; all four owned clusters are absent.
`docs/tasks/artifacts/signoff_review/bootstrap-server.md` records the matched
baseline, observed contention, rollback, real commit/response-loss recovery,
malformed storage, migration and fifteen-second shared-budget controls. The next CLI child will persist pending requests,
validate replies and durably publish state before clearing pending recovery.
Until then, the existing CLI still needs operator reconciliation after an
unrecoverable no-key response loss. The complete selected contract is
`docs/decisions/2026-09-09_bootstrap-recovery.md`.

## Guard lifetime and failure handling

The guard accepts one to eight predeclared tenant/mode entries. Duplicate entries
take the strongest mode; full keys are sorted before locking. It cannot upgrade
an existing shared guard. A guarded executor checks its tenant and required mode,
while the caller remains responsible for actual permission and tenant-bound SQL.
Backfilled and newly created anchors confer no identity or authority.

| Example within the qualified primitive | Behavior |
| --- | --- |
| Two shared operations for tenant A | Both can hold the guard together. |
| An exclusive operation for A while a shared operation holds A | Wait until the shared operation finishes; a second remaining shared holder still excludes it. |
| An exclusive operation for B while A is occupied | B can progress independently. |
| An operation declares B shared, A shared, then A exclusive | Acquire A exclusive before B shared, irrespective of input order. |
| A callback returns a refusal as a successful value, with evidence intended to persist | Commit that value and its local evidence together. |
| A callback returns a typed domain error after provisional writes | Roll back those writes and any new anchor; preserve the exact error. |
| A callback encounters a SQL error or is cancelled | Do not return success; discard the connection and roll back unfinished work. Cleanup is asynchronous. |

The default lock limit is 5 seconds, the statement limit 10 seconds, and the whole
operation limit 15 seconds, including pool acquisition and commit. Internal limits
may be shorter, never longer or disabled. An operation samples database time when
it evaluates authority, after preceding waits. The guard itself does not freeze
time or prove that a later response was delivered before expiry.

The cancellation control found a setup gap before SQLx acknowledged BEGIN: the
same backend was returned to the pool still inside a transaction. The owner now
holds the connection before that await and permits reuse only after an acknowledged
successful commit. Tests check replacement of the cancelled backend and normal
reuse/reset after healthy commit. A commit acknowledgment deadline remains
**unconfirmed**, because PostgreSQL can still finish a COMMIT already sent. The
control observes that exact case and reads back the one original row; the runner
does not retry or invent a success receipt. This primitive creates no new HTTP
receipt or final-effect API; those interfaces retain their separately owned work.

All four crates that embed migrations now declare their migration directory as a
build dependency. This addresses the observed cached executable that lacked 0056
after an ordinary incremental build. The guard migration preserves every original
identity, boundary, grant and authorization row; even an invalid historical
grant/parent relationship is preserved as evidence, without inferring permission.
Qualification and exact failure/cleanup records are in
`docs/tasks/artifacts/signoff_review/tenant-guard-qualification.md`.
The final foundation gate passes 35 controls (13 live guard, one pure limits,
three upgrades and 18 existing authority), 28 migration rebuild/cache checks and
four-crate strict lint. All results and shutdown are consumed; owned clusters and
temporary probes are removed. This is qualification of the named primitive and
migration behavior, with application integration still pending.
Seven additional commit-checker controls ensure nested evidence files can accompany
their real owning task tree and cannot replace that tree. They also preserve
refusals for missing/unchecked boxes and unrelated evidence. This corrects file
selection; broader doctrine accuracy remains under `.11.2`.

Foreign inbox operations and shared registry mutations require their own corrected
authority checks and unchanged-state controls under `.3.5` and `.3.2`.

Site authority and workload certificate checks do not replace production caller
authentication. The development header trust and the open external G6/G7 gates remain
material deployment limits.
